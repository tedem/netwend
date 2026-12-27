#!/usr/bin/env swift
// Builds the app's icon files from their two sources in apps/desktop/src-tauri/icons:
//
//   Netwend.icon       macOS: the layers, edited in Icon Composer
//   icon-windows.svg   Windows: the mark on a clear background
//
//   swift scripts/build-icons.swift
//
// Tauri bundles Netwend.icon itself for macOS 26 and newer. This makes the rest: icon.icns for older
// versions, with the margin and shadow Apple's own tool draws, the PNG files, and icon.ico.
// Needs macOS and Xcode 26 or newer.
import AppKit

let icons = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
    .deletingLastPathComponent().appendingPathComponent("apps/desktop/src-tauri/icons")
let files = FileManager.default
let work = files.temporaryDirectory.appendingPathComponent("netwend-icons-\(getpid())")

func run(_ arguments: String...) throws {
    let process = Process()
    process.executableURL = URL(fileURLWithPath: "/usr/bin/xcrun")
    process.arguments = arguments
    process.standardOutput = FileHandle.nullDevice
    try process.run()
    process.waitUntilExit()
    guard process.terminationStatus == 0 else { fail("\(arguments[0]) failed") }
}

func fail(_ reason: String) -> Never {
    try? files.removeItem(at: work)
    FileHandle.standardError.write(Data("build-icons: \(reason)\n".utf8))
    exit(1)
}

/// `image` as an sRGB PNG of `size` by `size` pixels.
func png(_ image: CGImage) -> Data {
    guard let data = NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])
    else { fail("no PNG") }
    return data
}

try files.createDirectory(at: work, withIntermediateDirectories: true)

// macOS: actool draws the icon for the systems that can't read its layers. It puts the large sizes
// in Assets.car and some of the small ones in an .icns file, so both are read.
let bundle = work.appendingPathComponent("Icon.bundle")
let output = bundle.appendingPathComponent("Contents/Resources")
try files.createDirectory(at: output, withIntermediateDirectories: true)
try files.copyItem(at: icons.appendingPathComponent("Netwend.icon"), to: work.appendingPathComponent("Icon.icon"))
try run(
    "actool", work.appendingPathComponent("Icon.icon").path, "--compile", output.path,
    "--app-icon", "Icon", "--output-partial-info-plist", work.appendingPathComponent("partial.plist").path,
    "--platform", "macosx", "--target-device", "mac", "--minimum-deployment-target", "13.0")

// Without an identifier, AppKit doesn't look into the bundle's Assets.car.
try (["CFBundleIdentifier": "com.netwend.icons"] as NSDictionary).write(to: bundle.appendingPathComponent("Contents/Info.plist"))

var drawn: [Int: Data] = [:]
let small = output.appendingPathComponent("Icon.icns")
let smallSizes = NSImage(data: try Data(contentsOf: small))
// The bundle would give this file in place of the image of the same name in Assets.car.
try files.removeItem(at: small)
let sources = [Bundle(url: bundle)?.image(forResource: "Icon"), smallSizes]
for case let image? in sources {
    for case let part in image.representations where drawn[part.pixelsWide] == nil {
        guard let picture = part.cgImage(forProposedRect: nil, context: nil, hints: nil) else { continue }
        drawn[part.pixelsWide] = png(picture)
    }
}

let iconset = work.appendingPathComponent("icon.iconset")
try files.createDirectory(at: iconset, withIntermediateDirectories: true)
for points in [16, 32, 128, 256, 512] {
    for (scale, suffix) in [(1, ""), (2, "@2x")] {
        guard let data = drawn[points * scale] else { fail("actool drew no \(points * scale)-pixel icon") }
        try data.write(to: iconset.appendingPathComponent("icon_\(points)x\(points)\(suffix).png"))
    }
}
try run("iconutil", "--convert", "icns", iconset.path, "--output", icons.appendingPathComponent("icon.icns").path)
for (name, size) in [("32x32", 32), ("128x128", 128), ("128x128@2x", 256), ("icon", 512)] {
    try drawn[size]?.write(to: icons.appendingPathComponent("\(name).png"))
}

// Windows: every size Windows 11 asks for, from 100% to 400%, each drawn from the vector, so that
// none is scaled on screen. Listed under "Icon scaling" in Microsoft's app icon guidelines.
let sizes = [16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 256]
guard let mark = NSImage(contentsOf: icons.appendingPathComponent("icon-windows.svg")) else { fail("no icon-windows.svg") }
let entries: [Data] = sizes.map { size in
    guard let context = CGContext(
        data: nil, width: size, height: size, bitsPerComponent: 8, bytesPerRow: 0,
        space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
    else { fail("no canvas") }
    NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: false)
    mark.draw(in: NSRect(x: 0, y: 0, width: size, height: size))
    guard let picture = context.makeImage() else { fail("no picture") }
    return png(picture)
}

func bytes<T: FixedWidthInteger>(_ value: T) -> Data { withUnsafeBytes(of: value.littleEndian) { Data($0) } }
var ico = bytes(UInt16(0)) + bytes(UInt16(1)) + bytes(UInt16(sizes.count))
var offset = 6 + 16 * sizes.count
for (size, entry) in zip(sizes, entries) {
    // A side of 256 is written as 0.
    ico += Data([UInt8(truncatingIfNeeded: size), UInt8(truncatingIfNeeded: size), 0, 0])
    ico += bytes(UInt16(1)) + bytes(UInt16(32)) + bytes(UInt32(entry.count)) + bytes(UInt32(offset))
    offset += entry.count
}
for entry in entries { ico += entry }
try ico.write(to: icons.appendingPathComponent("icon.ico"))

try files.removeItem(at: work)
print("build-icons: wrote icon.icns, icon.ico, and the PNG files in \(icons.path)")
