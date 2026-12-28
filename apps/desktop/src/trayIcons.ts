// App icons for the icon's menu, which takes plain pixels.

import type { TrayItem } from "./tray";
import type { Backend, TrayMenuItem } from "./types";

/** The menu draws them half as large: two pixels to a point. */
const SIZE = 36;
const drawn = new Map<string, Promise<number[] | null>>();

async function draw(backend: Backend, path: string): Promise<number[] | null> {
  const source = await backend.appIcon(path);
  if (!source) return null;
  const image = new Image();
  image.src = source;
  await image.decode();
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = SIZE;
  const context = canvas.getContext("2d");
  if (!context) return null;
  context.imageSmoothingQuality = "high";
  context.drawImage(image, 0, 0, SIZE, SIZE);
  return [...context.getImageData(0, 0, SIZE, SIZE).data];
}

function pixels(backend: Backend, path: string): Promise<number[] | null> {
  let icon = drawn.get(path);
  if (!icon) {
    icon = draw(backend, path).catch(() => null);
    drawn.set(path, icon);
  }
  return icon;
}

/** The items as the menu takes them, each app with its icon where it has one. */
export function withIcons(backend: Backend, items: TrayItem[]): Promise<TrayMenuItem[]> {
  return Promise.all(
    items.map(async (item): Promise<TrayMenuItem> => {
      if (item.kind === "menu") return { ...item, items: await withIcons(backend, item.items) };
      if (item.kind !== "action") return item;
      const { app, ...rest } = item;
      return { ...rest, icon: app ? await pixels(backend, app) : null };
    }),
  );
}
