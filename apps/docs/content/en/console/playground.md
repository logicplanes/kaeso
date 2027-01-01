---
title: Playground
description: Send one prompt to up to four models and compare their replies side by side.
order: 9
---

The **Playground** sends a prompt to up to four of the project's models at once and shows their replies side by side. Each column is its own conversation. Using it needs the right **Use the Playground**, which project admins and developers have.

It lists every kind of model the project can call, and each column takes the form of its model's kind: text, images, speech, sound effects, music, transcription, video or decisions. Embeddings, reranking and realtime models aren't listed.

## Compare models

1. Choose a model for the first column, and choose **Add column** for each further one. Search by name, id or provider, or narrow the list to one provider; models are grouped by provider, and the ones you chose recently come first. You can't choose a model whose provider has no key for this project, or one marked [Unavailable](models-and-aliases.md) because the provider doesn't serve it to the project's key. A model marked **Needs an API key** can't be chosen either: the project's key for its provider is an account, such as a [ChatGPT account](provider-keys.md#sign-in-with-a-chatgpt-account), which can't make images, speech, transcriptions or decisions.
2. Send a prompt to every model. When a chosen model reads files, the attach button adds them, named for what the models take, such as **Attach images**; you can also drop them anywhere on the page or paste them into the prompt box. Each model gets the files it reads: images and PDFs for a text model, an image for an image model that edits, audio for a transcription model. A text model gets them again with every later turn.
3. Read the replies. A column follows a reply as it arrives until you scroll up, and follows again when you scroll back to its end. Each reply shows the time to the first token, the total time, the tokens and the cost. A reply that failed shows the reason in its column, and one the model cut off says why, such as **Stopped at the output limit**. **Retry** sends that turn again. **Edit**, under the last prompt once no reply is arriving, takes that turn out of every column and puts its prompt and attachments back into the composer; sending answers in every column with the earlier turns as context, and **Undo** in the notice brings the turn back.

**Clear** empties every column's conversation; **Undo** in the notice brings it back. **Export** downloads the conversation as Markdown or JSON: each column's model and the page's parameters, then every turn's prompt, reply, time to first token, total time, tokens, cost and request id. Attachments and generated media are listed by name, without their bytes. The file is made in your browser; nothing is sent to the gateway.

The page's address holds the models and parameters, so a link opens the same comparison. A prompt you haven't sent yet stays in your browser. The conversation stays while the console is open in this tab, also when you visit other pages and come back. The console never stores it, so reloading or closing the tab ends it, and the browser asks first. **Try in Playground** in a model's sheet and **Open in Playground** on a logged request open such a link, the latter with the request's last message in the prompt box ([request logs](request-logs.md)).

## Try media models

One prompt goes to every column, so a text model and an image model can answer it side by side. Each media column shows what its model made in place of a reply:

| Kind | You send | You get |
| --- | --- | --- |
| Images | A prompt, and an image to change when the model edits images | The images, each with **Download**; press one to see it larger |
| Speech | The text to speak | An audio player with **Download** |
| Sound effects, music | A description | An audio player with **Download** |
| Transcription | An audio file, attached or recorded with **Record audio**, and an optional note | The transcript |
| Video | A prompt | The job's progress with **Cancel**, then the video with **Download** |

A video job takes minutes. The Playground asks about it every few seconds, less often the longer it runs. **Cancel** or **Stop** cancels it at the provider. Only you see the videos you start in the Playground.

A media reply shows the time it took and its cost. The cost reads **Unknown** when the model has no price for what it made, such as a recording whose length the browser doesn't state.

## Ask decision models

A decision model answers typed questions about what you send, each answer with its probabilities. A column with a decision model, such as Jev or Gemini Decision 1, asks it the questions. A model that also chats, such as GPT-6 Luna, chats until there are questions and is asked them from then on.

1. Choose **Questions** beside the prompt box, then **Add question** for each question. Each has a type, a name and instructions:

   | Type | The model answers |
   | --- | --- |
   | Yes/no | Yes or no, with what each means when you say so |
   | Choice | One of the options, each a value with what it means |
   | Score | A level from 0 up, each with a label or what it means |
   | Box | Where something is on the attached image, offered only when every chosen model draws boxes |

   Names must differ; a question without one is numbered. The questions keep to the strictest limits of the chosen models, such as GPT-6 Luna's 400 questions.
2. Send what the questions are about: text, or JSON when the prompt is a JSON object or array. Attach PNG or JPEG images when the model reads images; the text then goes first, each image after it.
3. Read the answers. Each question shows a bar with the probability of each option or level, the answer's bar marked, a score's value on its scale, and the confidence when the model gives one. A box is drawn on the image. A question the model refused says so in its row, and a refused request shows the reason in the column.

A chat model in the same comparison gets the same text and images as its prompt. The questions stay while the console is open in this tab, and each turn keeps the questions it asked. A decision shows the time it took, its tokens and its cost.

## Set parameters

**Parameters** sets what every column sends:

| Parameter | What it does |
| --- | --- |
| System instructions | Instructions sent before the conversation |
| Temperature, Top P | Sampling, sent only to models that accept temperature |
| Max output tokens | The longest reply |
| Reasoning effort | How much a reasoning model thinks, from **None** to **Max**, in the steps the chosen models take |
| Reasoning summary | Whether a reasoning model's thinking is summarized: **Auto**, **Concise**, **Detailed** or **Off** |

For media models, **Parameters** shows only what the chosen models take:

| Parameter | What it does |
| --- | --- |
| Image size, Images per prompt, Image quality | The size, how many images and the quality an image model makes |
| Voice | The voice a speech model speaks in |
| Length in seconds | How long a sound effect or a piece of music is |
| Transcript | **As spoken**, or **In English** for a transcription model that translates |

**Reset to defaults** clears every parameter except the system instructions.

## What a Playground request costs

Playground requests are real requests, charged to the project. They use the project's provider keys, your model access, and your limits and the project's. Key limits don't apply, because no key is used. The [request logs](request-logs.md) list them with the source **Playground**. Once a reply has finished, worked or failed, its last icon, **View in request log**, opens its entry, with the route, the timing and the exact bodies; without the right to read the log, a failed reply names its request id instead.

## Next steps

- [Models and aliases](models-and-aliases.md): Add the models you want to compare to the catalogue.
- [API keys](api-keys.md): Create a key to call the model you chose from an app.
