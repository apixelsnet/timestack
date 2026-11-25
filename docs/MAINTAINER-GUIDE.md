# TimeStack maintainer guide

The one-time setup that turns this repository into downloadable, updatable releases, step by step. Each part says what it is for, what you need, and exactly what to click or type. No programming is needed.

You do parts 2 to 5 **once**. After that, a release is one button ([part 6](#6-publish-a-release)).

**Contents**

1. [What you need](#1-what-you-need)
2. [Make the update signing key](#2-make-the-update-signing-key)
3. [Put the key into GitHub](#3-put-the-key-into-github)
4. [Set up "Sign in with Google"](#4-set-up-sign-in-with-google)
5. [Set up "Sign in with Microsoft"](#5-set-up-sign-in-with-microsoft)
6. [Publish a release](#6-publish-a-release)
7. [Run your own sync server](#7-run-your-own-sync-server)
8. [Build for macOS](#8-build-for-macos)
9. [Build on your own PC with the client IDs](#9-build-on-your-own-pc-with-the-client-ids)
10. [Everything GitHub stores, at a glance](#10-everything-github-stores-at-a-glance)

---

## 1. What you need

| What | Why | Cost |
| --- | --- | --- |
| Admin rights on this GitHub repository | To add variables and secrets and run workflows | Free |
| A Windows PC with **Terminal** (PowerShell) | To make the signing key | Free |
| A Google account | For "Sign in with Google" ([part 4](#4-set-up-sign-in-with-google)) | Free |
| A Microsoft account | For "Sign in with Microsoft" ([part 5](#5-set-up-sign-in-with-microsoft)) | Free |
| A password manager (Bitwarden, 1Password, KeePass…) | To keep the signing key and its password safe | Free or paid |

Optional: the [GitHub CLI](https://cli.github.com) (`winget install GitHub.cli`, then `gh auth login`) lets you paste commands instead of clicking through GitHub's website. Both ways are shown.

---

## 2. Make the update signing key

**What it is for.** TimeStack installs an update only when it carries a valid signature from *your* key. This stops anyone else from pushing a fake update to your users. The key has two halves:

- the **public key**, which is built into every copy of TimeStack and may be seen by anyone;
- the **secret key** and its **password**, which only you and GitHub's release workflow may ever see.

> [!WARNING]
> **Never lose the secret key or its password, and never share them.** If you lose them, copies of TimeStack already installed can never be updated again: users would have to download a new version by hand. If someone else gets them, they could sign fake updates. Keep both in your password manager.

### Steps

1. Open **Terminal** (press **Win**, type `Terminal`, press **Enter**).
2. Install minisign, the signing tool:
   ```powershell
   winget install jedisct1.minisign
   ```
   Close Terminal and open it again, so it finds the new program.
3. Go to a private folder, for example your Documents:
   ```powershell
   cd $HOME\Documents
   ```
4. Make the key:
   ```powershell
   minisign -G -p timestack-update.pub -s timestack-update.key
   ```
   It asks for a password twice. Choose a long one and save it in your password manager **now**, as "TimeStack update key password".
5. Two files now exist in Documents:

   | File | What it is | Where it goes |
   | --- | --- | --- |
   | `timestack-update.pub` | The public key | GitHub variable `TIMESTACK_UPDATE_KEY` (only its second line) |
   | `timestack-update.key` | The secret key | GitHub secret `MINISIGN_KEY`, and your password manager |

6. Show the public key's second line; you need it in part 3:
   ```powershell
   (Get-Content timestack-update.pub)[1]
   ```
   It is one line of letters and numbers starting with `RW`.
7. Save the secret key in your password manager: open it in Notepad (`notepad timestack-update.key`), copy **all** its text, and store it as a secure note called "TimeStack update secret key".

---

## 3. Put the key into GitHub

GitHub keeps two kinds of settings for workflows:

- **Variables** can be read by anyone with access to the repository. The public key goes here.
- **Secrets** can never be read back, not even by you; only workflows can use them. The secret key and its password go here.

### On GitHub's website

1. Open the repository on GitHub and choose **Settings** (the tab at the top; you need admin rights).
2. In the left menu, choose **Secrets and variables › Actions**.
3. Open the **Variables** tab and choose **New repository variable**:
   - **Name:** `TIMESTACK_UPDATE_KEY`
   - **Value:** the `RW…` line from part 2, step 6.
   - Choose **Add variable**.
4. Open the **Secrets** tab and choose **New repository secret**, once for each:

   | Name | Secret |
   | --- | --- |
   | `MINISIGN_KEY` | The **whole** text of `timestack-update.key` (both lines) |
   | `MINISIGN_PASSWORD` | The password you chose in part 2, step 4 |

### Or with the GitHub CLI

In Terminal, in the folder with the key files:

```powershell
gh variable set TIMESTACK_UPDATE_KEY --repo apixelsnet/timestack --body (Get-Content timestack-update.pub)[1]
Get-Content timestack-update.key -Raw | gh secret set MINISIGN_KEY --repo apixelsnet/timestack
gh secret set MINISIGN_PASSWORD --repo apixelsnet/timestack
```

The last command asks you to paste the password; nothing is shown while you paste.

### Afterwards

Once the key is in your password manager and on GitHub, delete the two files from Documents:

```powershell
Remove-Item timestack-update.key, timestack-update.pub
```

---

## 4. Set up "Sign in with Google"

**What it is for.** Google only lets an app open its sign-in page when the app is registered with Google. Registering gives you a **client ID**, which is built into TimeStack. Without it, TimeStack's Google choice says sign-in is not set up.

### Steps

1. Open the [Google Cloud console](https://console.cloud.google.com) and sign in with your Google account.
2. **Make a project.** At the top, open the project list and choose **New project**. Name it `TimeStack` and choose **Create**. Make sure it is selected at the top afterwards.
3. **Turn on the APIs TimeStack uses.** Open **APIs & Services › Library**, then search for and **Enable** each of these:
   - **Google Calendar API**
   - **Gmail API**
   - **Google Tasks API**
4. **Describe the app.** Open **Google Auth Platform** (search for "OAuth consent screen" if you cannot find it) and choose **Get started**:
   - **App name:** `TimeStack`
   - **User support email:** your email
   - **Audience:** **External**
   - **Contact information:** your email
   - Agree to the policy and choose **Create**.
5. **List what TimeStack asks for.** In **Google Auth Platform › Data access**, choose **Add or remove scopes** and paste these into **Manually add scopes**:
   ```text
   openid
   email
   https://www.googleapis.com/auth/calendar
   https://www.googleapis.com/auth/gmail.modify
   https://www.googleapis.com/auth/gmail.send
   https://www.googleapis.com/auth/gmail.settings.basic
   https://www.googleapis.com/auth/tasks.readonly
   ```
   Choose **Update**, then **Save**.
6. **Allow your own accounts while testing.** In **Google Auth Platform › Audience**, under **Test users**, choose **Add users** and add the Google accounts that will use TimeStack (up to 100).
7. **Make the client ID.** In **Google Auth Platform › Clients**, choose **Create client**:
   - **Application type:** **Desktop app**
   - **Name:** `TimeStack`
   - Choose **Create**.
8. A window shows the **Client ID** (it ends in `.apps.googleusercontent.com`) and the **Client secret**. Copy both now, or choose **Download JSON**.
   > [!WARNING]
   > Google shows the client secret **only once**, in this window. If you close it without copying the secret, open the client under **Clients**, add a new secret, and use that one.

   (Google calls the second one a secret, but a program people download cannot really keep it secret. Store it as a GitHub secret anyway.)
9. **Put them into GitHub**, as in part 3:

   | Kind | Name | Value |
   | --- | --- | --- |
   | Variable | `TIMESTACK_GOOGLE_CLIENT_ID` | The Client ID |
   | Secret | `TIMESTACK_GOOGLE_CLIENT_SECRET` | The Client secret |

   Or with the CLI:
   ```powershell
   gh variable set TIMESTACK_GOOGLE_CLIENT_ID --repo apixelsnet/timestack --body "<client ID>"
   gh secret set TIMESTACK_GOOGLE_CLIENT_SECRET --repo apixelsnet/timestack
   ```

You do not need to set a redirect address. Google lets desktop apps return to the PC's own address (`http://127.0.0.1`), which is what TimeStack uses.

> [!IMPORTANT]
> **Testing mode limits.** While the app is in **Testing**, only the test users from step 6 can sign in, and Google asks them to sign in again every 7 days. To let anyone sign in, choose **Publish app** under **Audience**. Because TimeStack reads Gmail, Google then reviews the app, including a yearly security assessment by an approved company, which takes weeks and can cost money. For yourself, family and friends, Testing mode is enough.

---

## 5. Set up "Sign in with Microsoft"

**What it is for.** The same as Google: Microsoft needs the app registered, which gives a **client ID** (Microsoft calls it the *Application (client) ID*). Desktop apps get no secret from Microsoft, and need none.

### Steps

1. Open the [Microsoft Entra admin center](https://entra.microsoft.com) and sign in. A personal Microsoft account (Outlook.com, Hotmail) has no directory of its own to register apps in, and signing in with it alone ends in an error. Make a free [Azure account](https://azure.microsoft.com/free) with it first (Microsoft asks for a card to check who you are; app registrations cost nothing). That gives you a directory called **Default Directory**; check that it is the one shown at the top right.
2. Open **App registrations** and choose **New registration**:
   - **Name:** `TimeStack`
   - **Supported account types:** **Accounts in any organizational directory and personal Microsoft accounts** (so both work accounts and Outlook.com accounts can sign in).
   - **Redirect URI:** platform **Public client/native (mobile & desktop)**, address `http://localhost`
   - Choose **Register**.
3. **Add the address TimeStack returns to.** TimeStack listens on the PC's own address with a free port, as `http://127.0.0.1:<port>/`; Microsoft ignores the port. Open **Authentication**, and under **Mobile and desktop applications** choose **Add URI** and add:
   ```text
   http://127.0.0.1/
   ```
   Choose **Save**. If the page refuses it, open **Manifest** instead, find the list of redirect addresses (`"redirectUris"` under `"publicClient"`, or `"replyUrlsWithType"` in the older layout), add `http://127.0.0.1/` in the same form as the `http://localhost` entry, and choose **Save**.
4. **List what TimeStack asks for** (optional: people are asked at sign-in either way, but this makes the consent page clearer). Open **API permissions › Add a permission › Microsoft Graph › Delegated permissions**, tick `openid`, `email`, `offline_access`, `User.Read`, `Calendars.ReadWrite`, `Mail.ReadWrite`, `Mail.Send`, `MailboxSettings.ReadWrite` and `Tasks.Read`, and choose **Add permissions**.
5. Open **Overview** and copy the **Application (client) ID**.
6. **Put it into GitHub** as a variable:

   | Kind | Name | Value |
   | --- | --- | --- |
   | Variable | `TIMESTACK_MS_CLIENT_ID` | The Application (client) ID |

   Or: `gh variable set TIMESTACK_MS_CLIENT_ID --repo apixelsnet/timestack --body "<client ID>"`

> [!NOTE]
> Some organizations allow only approved apps for work and school accounts. Their administrator can approve TimeStack once in their own Entra admin center.

---

## 6. Publish a release

Once parts 2 to 5 are done, a release is started by hand from GitHub.

1. Optional: write down what changed. Open `CHANGELOG.md` on GitHub, choose the pencil (**Edit**), and list the changes under `## Unreleased`. The release notes are made from that section.
2. Open the repository's **Actions** tab.
3. Choose **Release** in the list on the left.
4. Choose **Run workflow** on the right. Leave the branch at **main**, and choose how far to move on from the last release:

   | Choice | When | Example |
   | --- | --- | --- |
   | **patch** | Only fixes | 0.2.0 → 0.2.1 |
   | **minor** | New features | 0.2.1 → 0.3.0 |
   | **major** | Big changes | 0.3.0 → 1.0.0 |

   Or type an exact version, such as `0.2.0`, which wins over the choice. The very first release is the version in `Cargo.toml` (0.1.0).
5. Leave **Publish the release** ticked. Untick it for a trial run: everything is built, tested and signed, nothing is published, and the installer and portable zip are kept with the run for one day.
6. Choose the green **Run workflow** button.
7. Wait for the green check mark. The first run takes about 35 minutes; later runs reuse the build image, downloads and compiled code kept from the run before, and are much quicker. A red cross means something failed: open the run, then the failed step, and read its last lines. A wrong signing key or password fails in the first minute (**Check the signing key**).

The workflow then:

- builds and tests TimeStack with the new version number;
- makes the installer and the portable zip;
- signs the update files with your key;
- publishes the release (for example `v0.2.0`) with the downloads;
- updates the fixed **update-channel** release, which installed copies check once a day;
- attaches winget manifests to the run, for a pull request to the winget catalog.

If that version was already released, the run stops and says so.

> [!TIP]
> You can also release by pushing a tag yourself: `git tag v0.2.0` and `git push origin v0.2.0`.

---

## 7. Run your own sync server

**What it is for.** A TimeStack account keeps spaces, tasks, habits, countdowns and settings the same on several PCs, and serves subscribe links and booking pages. It runs on a server **you** own, such as a home server or a small rented server. Without one, everything else in TimeStack still works.

### Step 1: Start the server

On the server, with [Docker](https://docs.docker.com/engine/install/) installed:

1. Build the server program: `bash build/ci.sh` (in the build container) writes `target/release/timestack-server`.
2. Make a folder on the server, for example `~/timestack-sync`, and copy into it the two files from `deploy/sync-server/` (`compose.yml` and `Dockerfile`) and the `timestack-server` program.
3. In that folder, make a file named `.env` with a long random database password:
   ```bash
   echo "POSTGRES_PASSWORD=$(openssl rand -hex 24)" > .env
   ```
4. Start it:
   ```bash
   docker compose up -d --build
   ```
5. The server now answers on port **8480** of that machine. In TimeStack, the **Sync server** address is `http://<server IP address>:8480`. Plain `http://` is accepted only with a home-network IP address (such as one starting with 192.168.), never a name, so a password cannot be sent unencrypted to a server elsewhere.

That is enough on your own home network.

### Step 2: Put HTTPS in front of it (before using it outside your home)

**What HTTPS is, in plain words.** Plain `http://` sends everything as readable text. Anyone between your PC and the server (public Wi-Fi, a hotel network, an internet provider) could read your password, your tasks and your sign-in token, and could even change them on the way. `https://` locks the connection, so only your PC and your server can read it, and it proves your PC is talking to *your* server and not an impostor. Browsers show it as the padlock next to the address.

Your home network is usually trusted, so plain `http://` is fine there. **As soon as a PC uses TimeStack away from home, it must reach the sync server through HTTPS.**

Pick one of these:

| Option | Good for | What you need |
| --- | --- | --- |
| **A. Home network only** | One home, PCs that do not leave it | Nothing: keep `http://<server IP address>:8480` |
| **B. Tailscale** | Your own PCs anywhere, with nothing opened to the internet | A free [Tailscale](https://tailscale.com) account, on the server and each PC |
| **C. Caddy with a domain** | Booking pages and subscribe links that other people open | A domain name, and ports 80 and 443 forwarded to the server |

**Option B: Tailscale.**

1. Install Tailscale on the server and on each PC, and sign in to the same Tailscale account on all of them.
2. In the Tailscale admin console, under **DNS**, turn on **MagicDNS** and **HTTPS Certificates**.
3. On the server, run:
   ```bash
   sudo tailscale serve --bg 8480
   ```
4. It prints an address like `https://server-name.tail1234.ts.net`. Use it as the **Sync server** in TimeStack.

Only your own devices can reach it, so booking pages and subscribe links work only for you.

**Option C: Caddy with a domain.** The compose file includes [Caddy](https://caddyserver.com), which gets and renews a free HTTPS certificate by itself.

1. Get a domain name (a free dynamic DNS name works too), and point a name such as `sync.example.com` at your home's public address.
2. On your router, forward ports **80** and **443** to the server.
3. Add the name to `.env` on the server:
   ```bash
   echo "DOMAIN=sync.example.com" >> .env
   ```
4. Start the server with the HTTPS part:
   ```bash
   docker compose --profile https up -d --build
   ```
5. Use `https://sync.example.com` as the **Sync server** in TimeStack.

> [!NOTE]
> The sync server has no email verification, password reset or rate limits yet, and anyone who can reach it can make an account. To reset a password, an administrator changes it in the Postgres database.

---

## 8. Build for macOS

**What it is for.** The macOS version is built on GitHub's Mac computers by the **macOS** workflow. It never runs by itself: on a private repository, every Mac minute counts as 10 of the free GitHub Actions minutes, so a 20-minute build uses about 200 of the 2,000 free minutes a month.

### Run it

1. Open the repository's **Actions** tab.
2. Choose **macOS** in the list on the left.
3. Choose **Run workflow**, leave the branch at **main**, and choose the green **Run workflow** button.
4. When it has a green check mark, open the run and download **timestack-macos** under **Artifacts**. It holds the `.dmg`.

Or with the CLI: `gh workflow run macos.yml --repo apixelsnet/timestack`

Without Apple secrets the `.dmg` is **unsigned**: on a Mac, right-click the app and choose **Open** the first time. Signing needs a paid [Apple Developer](https://developer.apple.com/programs/) membership, and these secrets (part 3 shows how to add them):

| Secret | What it is |
| --- | --- |
| `APPLE_CERTIFICATE` | Your "Developer ID Application" certificate exported as `.p12`, in base64: `[Convert]::ToBase64String([IO.File]::ReadAllBytes("cert.p12"))` |
| `APPLE_CERTIFICATE_PASSWORD` | The password of that `.p12` file |
| `APPLE_SIGNING_IDENTITY` | The certificate's name, such as `Developer ID Application: Your Name (TEAMID)` |
| `APPLE_ID` | Your Apple Account email |
| `APPLE_PASSWORD` | An app-specific password from appleid.apple.com |
| `APPLE_TEAM_ID` | Your 10-character Apple team ID |

---

## 9. Build on your own PC with the client IDs

`bash build/remote-build.sh` passes these to the build when they are set in your shell or in `build/local.env` (which is never committed):

```bash
TIMESTACK_GOOGLE_CLIENT_ID=<client ID>
TIMESTACK_GOOGLE_CLIENT_SECRET=<client secret>
TIMESTACK_MS_CLIENT_ID=<client ID>
```

Leave `TIMESTACK_UPDATE_KEY` out of your own builds unless you also sign their releases; a build without it never offers updates.

---

## 10. Everything GitHub stores, at a glance

**Settings › Secrets and variables › Actions**

| Kind | Name | From | Used by |
| --- | --- | --- | --- |
| Variable | `TIMESTACK_UPDATE_KEY` | Part 2: the second line of `timestack-update.pub` | Release |
| Secret | `MINISIGN_KEY` | Part 2: all of `timestack-update.key` | Release |
| Secret | `MINISIGN_PASSWORD` | Part 2: the key's password | Release |
| Variable | `TIMESTACK_GOOGLE_CLIENT_ID` | Part 4 | Release, macOS |
| Secret | `TIMESTACK_GOOGLE_CLIENT_SECRET` | Part 4 | Release, macOS |
| Variable | `TIMESTACK_MS_CLIENT_ID` | Part 5 | Release, macOS |
| Secrets | `APPLE_*` | Part 8 (optional) | macOS |
