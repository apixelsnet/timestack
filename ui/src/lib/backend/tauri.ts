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
    openUrl: (url) => invoke('open_url', { url }),
    openDataFolder: () => invoke('open_data_folder'),
    accounts: () => invoke('accounts'),
    addCalDav: (url, user, password, space) => invoke('add_caldav', { url, user, password, space }),
    addIcs: (url, name, space) => invoke('add_ics', { url, name, space }),
    importIcs: (text, space) => invoke('import_ics', { text, space }),
    removeAccount: (id) => invoke('remove_account', { id }),
    syncNow: () => invoke('sync_now'),
    testReminder: () => invoke('test_reminder'),
    signIn: (provider, space) => invoke('sign_in', { provider, space }),
    addImap: (name, address, password, imap, smtp, space) => invoke('add_imap', { name, address, password, imap, smtp, space }),
    mailList: (q) => invoke('mail_list', { ...q }),
    mailCounts: (accounts) => invoke('mail_counts', { accounts }),
    mailBody: (id) => invoke('mail_body', { id }),
    mailAction: (ids, action) => invoke('mail_action', { ids, action }),
    mailSend: (draft) => invoke('mail_send', { draft }),
    mailUnsend: (id) => invoke('mail_unsend', { id }),
    mailScreen: (id, verdict) => invoke('mail_screen', { id, verdict }),
    mailAttachment: (id, index) => invoke('mail_attachment', { id, index }),
    mailToTask: (id) => invoke('mail_to_task', { id }),
    mailInvite: (id, answer) => invoke('mail_invite', { id, answer }),
    mailUnsubscribe: (id) => invoke('mail_unsubscribe', { id }),
    mailAutoReply: (on, from, to, message, accounts) => invoke('mail_auto_reply', { on, from, to, message, accounts }),
    mirrorCalendar: (account, name) => invoke('mirror_calendar', { account, name }),
    mirrorNow: () => invoke('mirror_now'),
    exportIcs: (space) => invoke('export_ics', { space }),
    importTasks: (account, token, space) => invoke('import_tasks', { account, token, space }),
    onMail: (handler) => {
      void listen<string>('mail-sent', (e) => handler('sent', e.payload));
      void listen<string>('mail-error', (e) => handler('error', e.payload));
    },
    onCommand: (handler) => { void listen<string>('command', (e) => handler(e.payload)); },
    onDataChanged: (handler) => { void listen('data-changed', () => handler()); },
    startCommand: () => window.__TIMESTACK_CMD__ ?? null,
  };
}
