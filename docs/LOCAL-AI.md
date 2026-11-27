# Run AI on your own PC

TimeStack's AI features (email summaries, reply drafts, dates found in mail, questions about your plans and the daily brief) can run on your own computer instead of an online service. This is free, works without an account, and nothing leaves your PC. You need about 15 minutes and a few GB of free disk space.

This guide uses **[Ollama](https://ollama.com)**, a free, open-source program that runs AI models. **LM Studio** works too; see [the end of this guide](#lm-studio-instead-of-ollama).

## 1. Find out what your PC has

Two numbers decide which model runs well:

- **Memory (RAM):** open Windows **Settings › System › About** and read **Installed RAM**.
- **Graphics memory:** open **Task Manager** (Ctrl+Shift+Esc) › **Performance** › **GPU** and read **Dedicated GPU memory**. If there is no such line, or it is under 4 GB, go by the RAM alone.

## 2. Pick a model

All of these are open source (Apache 2.0) and good at writing and summarizing for their size. Bigger models write better but answer more slowly and need more memory.

| Your PC | Model to type in TimeStack | Download (about) | What to expect |
|---|---|---|---|
| 8 GB RAM, no graphics card | `qwen3:1.7b` | 1.4 GB | Short summaries in under a minute. Fine for one email at a time. |
| 16 GB RAM, or a graphics card with 4–6 GB | `qwen3:4b` **(recommended start)** | 2.5 GB | Good summaries and replies. The best balance for most PCs. |
| 16–32 GB RAM, or a graphics card with 8 GB | `qwen3:8b` | 5.2 GB | Better writing; handles long threads. |
| 32 GB RAM, or a graphics card with 12–16 GB | `qwen3:14b` | 9.3 GB | Close to online services for everyday mail. |
| 64 GB RAM, or a graphics card with 24 GB | `qwen3:30b` | 19 GB | The strongest here, and quicker than its size suggests: it uses only part of itself for each word. |

Not sure? Start with `qwen3:4b`. If it is too slow, go one row up; if your PC handles it easily, try one row down.

Other good open-source choices: `granite3.3:8b` (IBM, written for business text), `phi4-mini` (Microsoft, MIT license, quick on older PCs) and `gpt-oss:20b` (OpenAI, Apache 2.0; needs 16 GB of graphics memory or 32 GB of RAM). Llama and Gemma models work too, but their licenses are their makers' own rather than open source. Newer models appear often: [ollama.com/library](https://ollama.com/library) lists them with their sizes.

## 3. Install Ollama and download the model

1. Download Ollama for Windows from [ollama.com/download](https://ollama.com/download) and install it. From then on it runs in the background, with an icon in the taskbar's notification area.
2. Open **Terminal** (or PowerShell) from the Start menu and type, with the model you picked:

   ```
   ollama pull qwen3:4b
   ```

   Wait for the download to finish.
3. Check that it works:

   ```
   ollama run qwen3:4b "Say hello in five words."
   ```

   An answer means the model is ready. `ollama list` shows the exact names of the models you have.

## 4. Connect TimeStack

1. Open **Settings › AI** and turn on **AI features**.
2. Under **Provider**, choose **Ollama (on this PC)**. No API key is needed.
3. Leave **Server address** as it is (`http://localhost:11434`).
4. In **Model**, type the model's name exactly as `ollama list` shows it, including the part after the colon, for example `qwen3:4b`.
5. Click **Check connection**. It should show **Connected** in green, with "qwen3:4b answers." beside it. **Not connected** in red comes with the reason.
6. Optional: under **Where it can help**, untick the **Spaces** whose mail and events the AI should not see.

Try it: open an email in Mail and click **Summarize**. In a new email, type **/** at the start of a line and describe what to write. To get the next words in gray as you write (Tab takes them), turn on **Suggest as I write** in **Settings › AI**; a small model such as `qwen3:4b` or `qwen3:8b` keeps them quick. Select text in an email to rewrite it, use **Reply ideas** under an email, or type a question in the mail search box and press Enter.

## If something does not work

| What you see | What to do |
|---|---|
| Check connection says it cannot connect | Ollama is not running. Start **Ollama** from the Start menu, then check again. |
| "the server has no model …" | The name in **Model** does not match. Copy it from `ollama list`, including the part after the colon (`qwen3:4b`, not `qwen3`). |
| Answers take minutes | The model is too big for this PC. Pick one row up in the table, such as `qwen3:1.7b`. Closing games and other heavy apps helps too. |
| Long email threads lose their beginning | In the Ollama app's **Settings**, raise **Context length** (8k or more), if your PC has the memory for it. |
| Answers are slow to start | TimeStack asks Ollama and LM Studio to answer without thinking first, which keeps Qwen3 at about a second for most requests on a graphics card. The first request after a few idle minutes waits while the model loads; a smaller model loads faster. |

To remove a model you no longer want: `ollama rm qwen3:4b`.

## LM Studio instead of Ollama

[LM Studio](https://lmstudio.ai) does the same with windows and buttons instead of commands.

1. Install LM Studio, search for a model from the table above (such as Qwen3 4B) and download it.
2. Turn on its local server (in its **Developer** tab) and load the model.
3. In TimeStack, choose **LM Studio (on this PC)** under **Provider**, leave **Server address** as `http://localhost:1234/v1`, and leave **Model** empty to use the model loaded in LM Studio.
4. Click **Check connection**.

## Privacy

With Ollama or LM Studio, TimeStack sends the email or events you point at only to `localhost`, the model program on this PC. Nothing goes over the internet. [PRIVACY.md](../PRIVACY.md) lists every connection TimeStack makes.
