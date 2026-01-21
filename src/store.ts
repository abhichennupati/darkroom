import { load } from "@tauri-apps/plugin-store";

const store = await load("settings.json", { autoSave: true });

export async function getWorkingDir(): Promise<string | null> {
  return await store.get<string>("WORKING_DIR") ?? null;
}

export async function setWorkingDir(path: string): Promise<void> {
  await store.set("WORKING_DIR", path);
}
