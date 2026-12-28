//! An app's own icon, read from its files: the `.icns` in a macOS bundle, or
//! the icon inside a Windows program. Nothing is drawn or converted, so the
//! window gets the picture as the app's maker saved it, a PNG or an ICO.

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// Larger parts than this aren't icons, whatever a file says.
const MOST_BYTES: usize = 4 * 1024 * 1024;

/// The smallest width that is still sharp where the window shows it, on a
/// display with two pixels to a point.
const WANTED: u32 = 96;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

/// The icon of the app at `app`; `None` when it has none that a web view
/// can show.
pub fn of(app: &Path) -> Option<Vec<u8>> {
    if app
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
    {
        Program::open(app)?.icon()
    } else {
        bundle_icon(app)
    }
}

/// The picture in the bundle's `CFBundleIconFile`.
fn bundle_icon(app: &Path) -> Option<Vec<u8>> {
    let info = plist::Value::from_file(app.join("Contents/Info.plist")).ok()?;
    let name = info
        .as_dictionary()?
        .get("CFBundleIconFile")?
        .as_string()?
        .to_owned();
    // Only a name in Resources, never a way out of the bundle.
    let name = Path::new(&name).file_name()?.to_str()?;
    let file = if name.ends_with(".icns") {
        name.to_owned()
    } else {
        format!("{name}.icns")
    };
    largest_needed(&fs::read(app.join("Contents/Resources").join(file)).ok()?)
}

/// The PNG in an `.icns` that is nearest to what the window needs.
fn largest_needed(icns: &[u8]) -> Option<Vec<u8>> {
    if icns.get(..4)? != b"icns" {
        return None;
    }
    let mut pictures = Vec::new();
    let mut at = 8;
    while let Some(head) = icns.get(at..at + 8) {
        let length = u32::from_be_bytes(head[4..8].try_into().ok()?) as usize;
        let Some(picture) = icns.get(at + 8..at.checked_add(length)?) else {
            break;
        };
        if picture.starts_with(PNG) {
            // The width stands right after the signature and the first chunk's head.
            let width = picture.get(16..20)?;
            pictures.push((u32::from_be_bytes(width.try_into().ok()?), picture));
        }
        at += length.max(8);
    }
    nearest(pictures, |picture| picture.0).map(|(_, picture)| picture.to_vec())
}

/// The smallest that is at least [`WANTED`] wide, or else the widest.
fn nearest<T>(pictures: Vec<T>, width: impl Fn(&T) -> u32) -> Option<T> {
    pictures.into_iter().min_by_key(|picture| {
        let width = width(picture);
        if width >= WANTED {
            (0, width)
        } else {
            (1, u32::MAX - width)
        }
    })
}

/// A Windows program, read in parts: Some are hundreds of megabytes.
struct Program {
    file: File,
    /// Where its resources start: in the file, and in memory once it runs.
    resources: u64,
    address: u32,
}

/// The kinds of resources an icon is made of.
const ICON: u32 = 3;
const ICON_GROUP: u32 = 14;

impl Program {
    fn open(path: &Path) -> Option<Self> {
        let mut file = File::open(path).ok()?;
        let start = read(&mut file, 0, 64)?;
        if start.get(..2)? != b"MZ" {
            return None;
        }
        let header = u64::from(number(&start, 0x3c)?);
        let coff = read(&mut file, header, 24)?;
        if coff.get(..4)? != b"PE\0\0" {
            return None;
        }
        let sections = usize::from(short(&coff, 6)?);
        let size = usize::from(short(&coff, 20)?);
        let optional = read(&mut file, header + 24, size)?;
        // A 64-bit program has 16 more bytes before its list of tables.
        let tables = match short(&optional, 0)? {
            0x10b => 96,
            0x20b => 112,
            _ => return None,
        };
        // The third table is the resources.
        let address = number(&optional, tables + 16)?;
        let list = read(&mut file, header + 24 + size as u64, sections * 40)?;
        list.as_chunks::<40>()
            .0
            .iter()
            .find_map(|section| {
                let from = number(section, 12)?;
                let length = number(section, 16)?;
                let inside = address.checked_sub(from)?;
                (address != 0 && inside < length).then_some(())?;
                Some(u64::from(number(section, 20)?) + u64::from(inside))
            })
            .map(|resources| Self {
                file,
                resources,
                address,
            })
    }

    /// The program's first icon group is the one Explorer shows.
    fn icon(&mut self) -> Option<Vec<u8>> {
        let group = self.resource(ICON_GROUP, None)?;
        let count = usize::from(short(&group, 4)?);
        let mut entries: Vec<&[u8; 14]> =
            group.get(6..)?.as_chunks().0.iter().take(count).collect();
        // A width of 256 doesn't fit in the byte and is written as zero.
        let width = |entry: &&[u8; 14]| match entry[0] {
            0 => 256,
            width => u32::from(width),
        };
        // The colors decide among pictures of one size.
        entries.sort_by_key(|entry| std::cmp::Reverse(short(*entry, 6)));
        let entry = nearest(entries, width)?;
        let picture = self.resource(ICON, Some(u32::from(short(entry, 12)?)))?;
        if picture.starts_with(PNG) {
            return Some(picture);
        }
        // An ICO file with the one picture: its head, the entry with the
        // place of the picture instead of its number, and the picture.
        let mut ico = vec![0, 0, 1, 0, 1, 0];
        ico.extend(&entry[..8]);
        ico.extend(u32::try_from(picture.len()).ok()?.to_le_bytes());
        ico.extend(22u32.to_le_bytes());
        ico.extend(picture);
        Some(ico)
    }

    /// The resource of `kind` with `id`, or the first one; in the first
    /// language it has.
    fn resource(&mut self, kind: u32, id: Option<u32>) -> Option<Vec<u8>> {
        let names = self.folder(0, Some(kind))?;
        let languages = self.folder(names, id)?;
        let place = self.folder(languages, None)?;
        let entry = read(&mut self.file, self.resources + u64::from(place), 8)?;
        let inside = number(&entry, 0)?.checked_sub(self.address)?;
        let size = number(&entry, 4)? as usize;
        read(&mut self.file, self.resources + u64::from(inside), size)
    }

    /// Where the entry `id`, or the first one, of the folder at `at` leads.
    fn folder(&mut self, at: u32, id: Option<u32>) -> Option<u32> {
        let at = self.resources + u64::from(at);
        let head = read(&mut self.file, at, 16)?;
        let count = usize::from(short(&head, 12)?) + usize::from(short(&head, 14)?);
        read(&mut self.file, at + 16, count * 8)?
            .as_chunks::<8>()
            .0
            .iter()
            .find(|entry| id.is_none() || number(*entry, 0) == id)
            // The highest bit only says that a folder follows.
            .and_then(|entry| Some(number(entry, 4)? & 0x7fff_ffff))
    }
}

fn read(file: &mut File, at: u64, length: usize) -> Option<Vec<u8>> {
    if length > MOST_BYTES {
        return None;
    }
    let mut bytes = vec![0; length];
    file.seek(SeekFrom::Start(at)).ok()?;
    file.read_exact(&mut bytes).ok()?;
    Some(bytes)
}

fn short(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn number(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The start of a PNG that is `width` wide, with `mark` to tell it apart.
    fn png(width: u32, mark: u8) -> Vec<u8> {
        let mut bytes = PNG.to_vec();
        bytes.extend([0, 0, 0, 13]);
        bytes.extend(b"IHDR");
        bytes.extend(width.to_be_bytes());
        bytes.push(mark);
        bytes
    }

    fn icns(parts: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
        let mut bytes = b"icns\0\0\0\0".to_vec();
        for (kind, data) in parts {
            bytes.extend(*kind);
            bytes.extend((data.len() as u32 + 8).to_be_bytes());
            bytes.extend(data);
        }
        bytes
    }

    #[test]
    fn a_bundle_gives_the_picture_that_is_just_large_enough() {
        let folder = tempfile::tempdir().unwrap();
        let app = folder.path().join("Some.app");
        fs::create_dir_all(app.join("Contents/Resources")).unwrap();
        let mut info = plist::Dictionary::new();
        info.insert("CFBundleIconFile".into(), "AppIcon".into());
        plist::Value::Dictionary(info)
            .to_file_xml(app.join("Contents/Info.plist"))
            .unwrap();
        let file = icns(&[
            (b"TOC ", vec![1; 8]),
            (b"ic10", png(1024, 1)),
            (b"ic11", png(32, 2)),
            (b"ic07", png(128, 3)),
        ]);
        fs::write(app.join("Contents/Resources/AppIcon.icns"), file).unwrap();
        assert_eq!(of(&app), Some(png(128, 3)));
    }

    #[test]
    fn small_pictures_give_the_widest_and_broken_files_none() {
        let small = icns(&[(b"ic11", png(32, 1)), (b"ic12", png(64, 2))]);
        assert_eq!(largest_needed(&small), Some(png(64, 2)));
        assert_eq!(largest_needed(&icns(&[(b"it32", vec![0; 40])])), None);
        assert_eq!(largest_needed(b"icns\0\0\0\0ic07\xff\xff\xff\xffx"), None);
        assert_eq!(largest_needed(b"not an icon"), None);
        assert_eq!(of(Path::new("/nowhere/Some.app")), None);
        assert_eq!(of(Path::new("/nowhere/some.exe")), None);
    }

    /// A 64-bit program with nothing but an icon group of `pictures`, each
    /// a width and its data.
    fn program(pictures: &[(u8, Vec<u8>)]) -> Vec<u8> {
        const ADDRESS: u32 = 0x5000;
        const FOLDER: u32 = 0x8000_0000;
        let folder = |entries: &[(u32, u32)]| {
            let mut bytes = vec![0; 14];
            bytes.extend((entries.len() as u16).to_le_bytes());
            for (id, to) in entries {
                bytes.extend(id.to_le_bytes());
                bytes.extend(to.to_le_bytes());
            }
            bytes
        };
        let many = pictures.len() as u32;
        // The folders have a known size, so their places are known too.
        let icons = 16 + 2 * 8;
        let group = icons + 16 + many * 8;
        let languages = group + 16 + 8;
        let entries = languages + (many + 1) * 24;
        let mut data_at = entries + (many + 1) * 16;

        let mut tree = folder(&[(ICON, FOLDER | icons), (ICON_GROUP, FOLDER | group)]);
        let ids: Vec<_> = (0..many)
            .map(|index| (index + 1, FOLDER | (languages + index * 24)))
            .collect();
        tree.extend(folder(&ids));
        tree.extend(folder(&[(1, FOLDER | (languages + many * 24))]));
        for index in 0..=many {
            tree.extend(folder(&[(1033, entries + index * 16)]));
        }
        let mut list = vec![0, 0, 1, 0, many as u8, 0];
        for (index, (width, data)) in pictures.iter().enumerate() {
            list.extend([*width, *width, 0, 0, 1, 0, 32, 0]);
            list.extend((data.len() as u32).to_le_bytes());
            list.extend((index as u16 + 1).to_le_bytes());
        }
        let parts: Vec<&Vec<u8>> = pictures
            .iter()
            .map(|picture| &picture.1)
            .chain([&list])
            .collect();
        for part in &parts {
            tree.extend((ADDRESS + data_at).to_le_bytes());
            tree.extend((part.len() as u32).to_le_bytes());
            tree.extend([0; 8]);
            data_at += part.len() as u32;
        }
        for part in parts {
            tree.extend(part);
        }

        let mut bytes = b"MZ".to_vec();
        bytes.resize(0x3c, 0);
        bytes.extend(64u32.to_le_bytes());
        bytes.extend(b"PE\0\0\x64\x86\x01\0");
        bytes.extend([0; 12]);
        bytes.extend(240u16.to_le_bytes());
        bytes.extend([0; 2]);
        let mut optional = 0x20bu16.to_le_bytes().to_vec();
        optional.resize(112 + 16, 0);
        optional.extend(ADDRESS.to_le_bytes());
        optional.resize(240, 0);
        bytes.extend(optional);
        let mut section = b".rsrc\0\0\0".to_vec();
        section.extend((tree.len() as u32).to_le_bytes());
        section.extend(ADDRESS.to_le_bytes());
        section.extend((tree.len() as u32).to_le_bytes());
        section.extend(400u32.to_le_bytes());
        section.resize(40, 0);
        bytes.extend(section);
        bytes.resize(400, 0);
        bytes.extend(tree);
        bytes
    }

    #[test]
    fn a_windows_program_gives_its_icon() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("Some.EXE");

        // Zero stands for 256, and that picture is a PNG in most programs.
        fs::write(&path, program(&[(32, vec![7; 50]), (0, png(256, 1))])).unwrap();
        assert_eq!(of(&path), Some(png(256, 1)));

        // An older one has bitmaps, which only an ICO file can hold.
        fs::write(&path, program(&[(16, vec![5; 20]), (48, vec![7; 50])])).unwrap();
        let ico = of(&path).unwrap();
        assert_eq!(ico[..6], [0, 0, 1, 0, 1, 0]);
        assert_eq!(ico[6], 48);
        assert_eq!(ico[14..22], [50, 0, 0, 0, 22, 0, 0, 0]);
        assert_eq!(ico[22..], [7; 50]);
    }

    #[test]
    fn a_program_cut_short_gives_none() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("some.exe");
        let whole = program(&[(48, vec![7; 50])]);
        for length in 0..whole.len() {
            fs::write(&path, &whole[..length]).unwrap();
            // The last bytes are the list of icons, read before all else.
            assert_eq!(of(&path), None, "{length} bytes");
        }
    }
}
