// The window's only way to the data. In the app it is Rust (tauri.ts); in a
// browser (`npm run dev`, tests) it is the sample backend (sample.ts).
// Feature doc: docs/features/03-window-shell.md
import type { Account, Bootstrap, Calendar, Countdown, Habit, Item, QuickAdd, Settings, Space } from '../types';
import { tauriBackend } from './tauri';
import { sampleBackend } from './sample';

export interface Backend {
  readonly kind: 'app' | 'sample';
  bootstrap(): Promise<Bootstrap>;
  ready(): Promise<void>;
  itemsBetween(from: string, to: string): Promise<Item[]>;
  openTasks(): Promise<Item[]>;
  saveItem(item: Item): Promise<Item>;
  deleteItem(id: string): Promise<void>;
  searchItems(query: string): Promise<Item[]>;
  parseQuick(text: string): Promise<QuickAdd>;
  quickAdd(text: string, space: string | null): Promise<Item>;
  newId(): Promise<string>;
  saveSpace(space: Space): Promise<void>;
  deleteSpace(id: string): Promise<void>;
  reorderSpaces(ids: string[]): Promise<void>;
  saveCalendar(calendar: Calendar): Promise<void>;
  saveSettings(settings: Settings): Promise<void>;
  resetSettings(): Promise<void>;
  saveHabit(habit: Habit): Promise<void>;
  deleteHabit(id: string): Promise<void>;
  saveCountdown(countdown: Countdown): Promise<void>;
  deleteCountdown(id: string): Promise<void>;
  openLink(url: string): Promise<void>;
  openDataFolder(): Promise<void>;
  accounts(): Promise<Account[]>;
  addCalDav(url: string, user: string, password: string, space: string | null): Promise<Account>;
  addIcs(url: string, name: string, space: string | null): Promise<Account>;
  importIcs(text: string, space: string | null): Promise<number>;
  removeAccount(id: string): Promise<void>;
  syncNow(): Promise<string[]>;
  testReminder(): Promise<void>;
  signIn(provider: 'google' | 'microsoft', space: string | null): Promise<Account>;
  onCommand(handler: (command: string) => void): void;
  onDataChanged(handler: () => void): void;
  startCommand(): string | null;
}

const inApp = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
export const backend: Backend = inApp ? tauriBackend() : sampleBackend();
