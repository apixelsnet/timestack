// Help tips: what to type in a field, in plain words, for people new to mail servers, app
// passwords and AI. Shown by ui/src/components/Help.svelte. Names of buttons and settings are
// copied from the source. Feature doc: docs/features/11-design.md
import { msg } from './lang';

const APP_PASSWORD =
  msg('Usually an app password: a separate password the service makes for one app, such as TimeStack. It is not the password you use on the service’s website, which is often refused. The note at the bottom says where to make one.');
const OTHER_ADDRESSES =
  msg('Only for addresses that deliver into this same mailbox, such as hello@yourdomain.com set up in iCloud+. TimeStack can then send from them too. Most people leave this empty.');

export const HELP = {
  space:
    msg('Spaces split your calendars and mail into parts of your life, such as Life and Work. Choose the space this account belongs to, or Shared (every space) to show it in all of them.'),

  // Add a mailbox
  mailService:
    msg('Who provides this email address. TimeStack fills in the server addresses for the services listed. Choose Another server for any other provider, such as your internet company or your workplace.'),
  mailName: msg('Any name you like, shown in the mailbox list, such as Personal or Work. Leave it empty to use the email address.'),
  mailAddress: msg('The address people send email to, such as name@example.com.'),
  mailLogin:
    msg('The name the mail server asks for when you sign in. For most services it is the email address, so leave this empty. With iCloud Mail on your own domain, type your @icloud.com address here.'),
  password: APP_PASSWORD,
  otherAddresses: OTHER_ADDRESSES,
  mailIncoming:
    msg('The server TimeStack reads your mail from (IMAP). It is filled in for the service you chose; change it only if your provider gives you another one. It looks like imaps://imap.example.com:993.'),
  mailOutgoing:
    msg('The server TimeStack sends your mail through (SMTP). It is filled in for the service you chose; change it only if your provider gives you another one. It looks like smtps://smtp.example.com:465.'),

  // Add a CalDAV account
  calService: msg('Where your calendars are kept. TimeStack fills in the server address for iCloud and Fastmail.'),
  calServer:
    msg('The web address of the calendar server. It is filled in for iCloud and Fastmail. For Nextcloud, it is your Nextcloud address followed by /remote.php/dav/. For another server, ask its provider for the CalDAV address.'),
  calUser: msg('The name you sign in to the service with, usually your email address.'),

  // Subscribe to a calendar link
  icsLink:
    msg('A web address for a calendar, ending in .ics or starting with webcal://. Websites offer it under names such as Subscribe, iCal or Add to calendar; Google Calendar calls it Secret address in iCal format.'),
  icsName: msg('What TimeStack calls this calendar. Leave it empty to use the name of the website it comes from.'),

  // Calendar side pane
  showOnly:
    msg('Quick filters: click one to show only the events that match it and hide the rest. Click it again to show everything.\nFrom email: events added from an email.\nDeep work: focus blocks.\nTravel: trips and events marked as travel.\nEvenings: events that start at 6 PM or later.'),
  exportIcs:
    msg('Saves the events of the space you are in (or of every space, in All) as an .ics file in your Downloads folder. Other calendar apps, such as Outlook or Google Calendar, can import it.'),

  // Settings › Accounts

  // Settings › Mail

  // Settings › AI
  aiProvider:
    msg('Who runs the AI model.\nOn this PC (Ollama, LM Studio): free and private, as nothing leaves your computer. You install the program and a model first, and it needs a reasonably fast PC.\nOnline services (Claude, OpenAI, Gemini and the others): work on any PC and need an API key from their website. They charge for use.'),
  aiKey:
    msg('An API key is a long secret code that lets TimeStack use your account with the provider. Make one on the provider’s website, usually under API keys, and paste it here. The provider may charge for each request.'),
  aiUrlLocal: msg('Where the model program on this PC listens. Leave it as it is unless you changed the port in Ollama or LM Studio.'),
  aiUrlCustom: msg('The address the provider gives for its OpenAI-compatible API. It usually ends in /v1.'),
  aiModelOllama:
    msg('The exact name of a model you downloaded, as the command ollama list shows it, including the part after the colon, such as qwen3:4b.'),
  aiModelLmStudio: msg('The model’s name as LM Studio shows it. Leave it empty to use the model loaded in LM Studio.'),
  aiModelOnline: msg('Leave it empty for the default model, or type the name of another one from the provider’s list of models.'),
  aiSuggest:
    msg('Lets the AI help without being asked. While you write an email, it guesses the next few words and shows them in gray after the cursor: press Tab to use them, or keep typing to ignore them. When you open an email, short reply ideas show under it. In the inbox, unread email that needs a reply or something done is marked. Each time, the text it needs (the email, or the words around the cursor) is sent to the provider. With Ollama or LM Studio, that stays on this PC.'),
  mcp:
    msg('MCP (Model Context Protocol) is a standard way for AI apps to read from other apps. Turn it on only if you use Claude Desktop or a similar app and want it to see your agenda and tasks.'),

  // Backups
  backupFolder:
    msg('The full path of a folder, such as D:\\Backups, or E:\\TimeStack on a USB drive. To copy one, open the folder in File Explorer, click the address bar and copy the text. A folder that OneDrive or Dropbox syncs keeps a copy online too.'),
  backupPassword:
    msg('A password you choose to lock your backups. Write it down: a backup cannot be opened without it, and nobody can reset it for you.'),
} as const;
