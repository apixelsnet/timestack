// Rust commands, in crates/timestack/src/commands.rs.
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { Backend } from './index';

declare global { interface Window { __TIMESTACK_CMD__?: string | null } }

export function tauriBackend(): Backend {
  return {
    kind: 'app',
    bootstrap: () => invoke('bootstrap'),
    ready: () => invoke('ready'),
    itemsBetween: (from, to) => invoke('items_between', { from, to }),
    openTasks: () => invoke('open_tasks'),
    saveItem: (item) => invoke('save_item', { item }),
    deleteItem: (id) => invoke('delete_item', { id }),
    searchItems: (query) => invoke('search_items', { query }),
    parseQuick: (text) => invoke('parse_quick', { text }),
    quickAdd: (text, space) => invoke('quick_add', { text, space }),
    newId: () => invoke('new_id'),
    saveSpace: (space) => invoke('save_space', { space }),
    deleteSpace: (id) => invoke('delete_space', { id }),
    reorderSpaces: (ids) => invoke('reorder_spaces', { ids }),
    saveCalendar: (calendar) => invoke('save_calendar', { calendar }),
    saveSettings: (settings) => invoke('save_settings', { settings }),
    resetSettings: () => invoke('reset_settings'),
    saveHabit: (habit) => invoke('save_habit', { habit }),
    deleteHabit: (id) => invoke('delete_habit', { id }),
    saveCountdown: (countdown) => invoke('save_countdown', { countdown }),
    deleteCountdown: (id) => invoke('delete_countdown', { id }),
    openLink: (url) => invoke('open_link', { url }),
    openDataFolder: () => invoke('open_data_folder'),
    accounts: () => invoke('accounts'),
    addCalDav: (url, user, password, space) => invoke('add_caldav', { url, user, password, space }),
    addIcs: (url, name, space) => invoke('add_ics', { url, name, space }),
    importIcs: (text, space) => invoke('import_ics', { text, space }),
    removeAccount: (id) => invoke('remove_account', { id }),
    syncNow: () => invoke('sync_now'),
    testReminder: () => invoke('test_reminder'),
    signIn: (provider, space) => invoke('sign_in', { provider, space }),
    onCommand: (handler) => { void listen<string>('command', (e) => handler(e.payload)); },
    onDataChanged: (handler) => { void listen('data-changed', () => handler()); },
    startCommand: () => window.__TIMESTACK_CMD__ ?? null,
  };
}
