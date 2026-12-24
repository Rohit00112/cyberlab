import { API_ORIGIN } from "@/lib/api/client";
import { authorizedFetch } from "@/lib/auth/token";

/** Splits a text stream into the `data` of its events. */
export async function* readEvents(body: ReadableStream<Uint8Array>): AsyncGenerator<string> {
  const reader = body.pipeThrough(new TextDecoderStream() as ReadableWritablePair<string, Uint8Array>).getReader();
  let rest = "";
  try {
    for (;;) {
      const { value, done } = await reader.read();
      if (done) return;
      const parts = (rest + value).split("\n\n");
      rest = parts.pop() ?? "";
      for (const part of parts) {
        const lines = part.split("\n").filter((line) => line.startsWith("data:"));
        if (lines.length > 0) yield lines.map((line) => line.slice(5).trimStart()).join("\n");
      }
    }
  } finally {
    await reader.cancel().catch(() => {});
  }
}

/** Follows an event stream until it ends. `EventSource` cannot send the access token. */
export async function follow(path: string, onData: (data: unknown) => void, signal: AbortSignal) {
  const response = await authorizedFetch(new Request(`${API_ORIGIN}/api/v1${path}`, { signal }));
  if (!response.ok || !response.body) throw new Error(`The stream answered ${response.status}.`);
  for await (const data of readEvents(response.body)) onData(JSON.parse(data));
}
