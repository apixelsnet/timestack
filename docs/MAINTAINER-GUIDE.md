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
7. [Build for macOS](#7-build-for-macos)
8. [Build on your own PC with the client IDs](#8-build-on-your-own-pc-with-the-client-ids)
9. [Everything GitHub stores, at a glance](#9-everything-github-stores-at-a-glance)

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
   - **People API** (contacts; without it, **Sync contacts** says that contacts are not available)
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
   https://www.googleapis.com/auth/tasks
   https://www.googleapis.com/auth/contacts
   ```
   People are asked for `contacts` only when they choose **Sync contacts** for an account.
   Choose **Update**, then **Save**. (Before 1.2, TimeStack asked for `tasks.readonly`; replace it.)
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
> **Testing mode limits.** While the app is in **Testing**, only the test users from step 6 can sign in, and Google asks them to sign in again every 7 days. For yourself, family and friends, that is enough. To let anyone sign in, go on below.

### Let anyone sign in

1. **Put the website on your domain.** Google wants a homepage and a privacy policy on a domain you own. They are in `site/`, and the **Website** workflow publishes them with GitHub Pages.
   - In the repository, open **Settings › Pages**, set **Custom domain** to a name of your domain such as `timestack.example.com`, and choose **Save**. Do this before the next step, so that nobody else can claim the name.
   - Where you manage the domain, add a `CNAME` record for that name with the value `apixelsnet.github.io`.
   - Back in **Settings › Pages**, tick **Enforce HTTPS** when it can be ticked. That can take up to 24 hours.
2. **Show Google that the domain is yours.** Add it in [Search Console](https://search.google.com/search-console) with a Google account that is an owner or editor of the Google Cloud project.
3. **Fill in the consent screen.** In **Google Auth Platform › Branding**, enter the homepage, the privacy policy (the homepage's address with `privacy/` at the end) and the domain under **Authorized domains**, and choose **Save**. **Publish app** cannot be chosen before this. The support email is shown to everyone who signs in.
4. **Publish.** In **Google Auth Platform › Audience**, choose **Publish app**. Anyone can sign in now, after a warning that the app is not verified, up to **100 new users in all**. Only verification lifts that limit.
5. **Ask for verification** in the **Verification Center**. Because TimeStack reads Gmail, Google asks for a reason for each permission and a video that shows the sign-in and what each permission is used for. The permissions listed in step 5 of the first part must be those the released version asks for. Google says that this can take several weeks. A yearly security assessment is for apps that can reach the data from a server; TimeStack has none, and Google decides.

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
4. **List what TimeStack asks for** (optional: people are asked at sign-in either way, but this makes the consent page clearer). Open **API permissions › Add a permission › Microsoft Graph › Delegated permissions**, tick `openid`, `email`, `offline_access`, `User.Read`, `Calendars.ReadWrite`, `Mail.ReadWrite`, `Mail.Send`, `MailboxSettings.ReadWrite`, `Tasks.ReadWrite` and `Contacts.ReadWrite` (asked for only with **Sync contacts**), and choose **Add permissions**.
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
4. Choose **Run workflow** on the right. Leave the branch at **main**, and leave the version choice at **auto**. TimeStack follows [Semantic Versioning](https://semver.org): **auto** reads the titles of the changes since the last release (they follow Conventional Commits) and picks the version:

   | The changes include | Version | Example |
   | --- | --- | --- |
   | A breaking change (`feat!:`, `fix!:`, or `BREAKING CHANGE:` in the description) | major; while the version is 0.y.z, minor | 1.4.2 → 2.0.0; 0.2.1 → 0.3.0 |
   | A new feature (`feat:`) | minor | 0.2.1 → 0.3.0 |
   | Only fixes and other changes | patch | 0.2.0 → 0.2.1 |

   You can choose **patch**, **minor** or **major**, or type an exact version such as `1.0.0`, but only one at least as big as the changes need: a smaller one stops the run in its first minute and says which version is needed. The very first release is the version in `Cargo.toml` (0.1.0).

   **A pre-release first.** To let people with **Get preview builds** on try a version before everyone, set **prerelease** to **beta** (or **alpha**, or **rc** for a release candidate). The run then makes the next pre-release of the version the changes need, numbered after the ones already out: `0.2.0-beta.1`, `0.2.0-beta.2`, then `0.2.0-rc.1`. A pre-release comes before its release (`0.2.0-beta.1` < `0.2.0`), is published as a GitHub pre-release, and leaves `CHANGELOG.md` as it is. Going back a stage (a beta after an rc) is refused. When it is ready, run again with **prerelease** at **none** to release `0.2.0` itself.
5. Leave the last box, for making the release, ticked. Untick it for a trial run: everything is built, tested and signed, nothing is published, and the installer and portable zip are kept with the run for one day.
6. Choose the green **Run workflow** button.
7. Wait for the green check mark. The first run takes about 35 minutes; later runs reuse the build image, downloads and compiled code kept from the run before, and are much quicker. A red cross means something failed: open the run, then the failed step, and read its last lines. A wrong signing key or password fails in the first minute (**Check the signing key**).

The workflow then:

- builds and tests TimeStack with the new version number;
- makes the installer and the portable zip, and `SHA256SUMS.txt` with the SHA-256 of both and of the program;
- adds a build attestation for those three files (not for a trial run), which `gh attestation verify` checks;
- signs the update files with your key;
- for a **pre-release**, publishes it on GitHub, where copies with **Get preview builds** on find it. The Microsoft Store takes no pre-releases, so nothing else is left to do;
- for a **release**, makes the Microsoft Store package and keeps the signed files for GitHub. **It tags and publishes nothing**: releases come to the Microsoft Store first.

If that version already has a tag, the run stops and says so. To see the version a run would pick, without running it: `bash build/next-version.sh auto`.

### A release: the Microsoft Store first, then GitHub

This needs the three `STORE_*` variables ([section 9](#9-everything-github-stores-at-a-glance)). The summary of the Release run shows what to do next, and its run number.

1. **Submit it to the Microsoft Store.** On the Release run, download **timestack-`<version>`-store** under **Artifacts** and unzip it. In [Partner Center](https://partner.microsoft.com), open TimeStack, put `TimeStack-<version>-store.msix` under **Packages** in a new submission, and submit it. The Store signs it.
2. **Publish it in the Microsoft Store.** After it passes certification, choose **Publish now** if the submission waits for you.
3. **Check it in the Microsoft Store.** Certification alone is not enough. Wait until customers can get that version: install or update TimeStack from the Store on a PC, and look at the version in **Settings › About**.
4. **Publish it on GitHub.** Open **Actions › Publish on GitHub › Run workflow**, enter the number of the Release run, tick the box about the Microsoft Store, and run it. It must be the run whose package you submitted. First it checks the run, the signatures, and the size and SHA-256 of the program. Then it tags the commit that was built and publishes the files that run signed, with the same program as in the Store package. Nothing is built again. It also updates the fixed **update-channel** release, which installed copies check once a day.

Do step 4 within 90 days. After that, GitHub has deleted the files. The winget manifests, for a pull request to the winget catalog, are with the Release run too. Use them after step 4.

After that, it opens a pull request, `chore(release): <version>`. It dates what was under `## Unreleased` in `CHANGELOG.md` when the release was built, as `## <version> (<date>)`. What was merged since then stays under `## Unreleased`. It also sets the version in `Cargo.toml`, and **Checks** is started on it. Merge it once both jobs pass: **main** takes changes only through a pull request whose checks pass (the Protect main ruleset; your admin role can bypass it).

**Between steps 1 and 4:**
- Do not change anything under `.github/workflows`. GitHub may then not let the workflow tag the older commit. Nothing is published in that case. Undo those changes on **main**, then run it again.
- If the Store asks for a fix before customers can get the version, merge the fix and run **Release** again. Nothing is tagged yet, so it gets the same version. Submit the new package, and use the number of the new run in step 4.
- Once customers can get a version from the Store, its number is used. A fix then gets a higher one. Do step 4 first, so that the next run picks it.

> [!TIP]
> You can also release by pushing a tag yourself: `git tag v0.2.0` and `git push origin v0.2.0`. The tag is checked the same way, so a version smaller than the changes need is refused. A release still comes to the Microsoft Store first, but its tag is there before that, so a fix the Store asks for needs a higher version. Use **Run workflow** for releases.

---

## 7. Build for macOS

**What it is for.** The macOS version is built on GitHub's Mac computers by the **macOS** workflow. It runs by itself on every push to **main** that changes the code, because Mac minutes cost nothing on a public repository. (On a private repository each Mac minute counts as 10 of the free minutes; there, remove the `push:` trigger and run it by hand.) A newer push stops a build still running.

### Run it by hand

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

## 8. Build on your own PC with the client IDs

`bash build/remote-build.sh` passes these to the build when they are set in your shell or in `build/local.env` (which is never committed):

```bash
TIMESTACK_GOOGLE_CLIENT_ID=<client ID>
TIMESTACK_GOOGLE_CLIENT_SECRET=<client secret>
TIMESTACK_MS_CLIENT_ID=<client ID>
```

Leave `TIMESTACK_UPDATE_KEY` out of your own builds unless you also sign their releases; a build without it never offers updates.

---

## 9. Everything GitHub stores, at a glance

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
| Variable | `STORE_IDENTITY_NAME` | Partner Center: Product identity, `Package/Identity/Name` | Release (Store package) |
| Variable | `STORE_PUBLISHER` | Partner Center: Product identity, `Package/Identity/Publisher` | Release (Store package) |
| Variable | `STORE_PUBLISHER_NAME` | Partner Center: Product identity, `Package/Properties/PublisherDisplayName` | Release (Store package) |
