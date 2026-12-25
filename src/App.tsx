import { useState, type FormEvent } from "react";
import { echo } from "./services/example";
import { GlanceIpcError } from "./services/ipc";

function App() {
  const [message, setMessage] = useState("");
  const [result, setResult] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setResult(null);
    setError(null);

    try {
      const response = await echo(message);
      setResult(`${response.appName}: ${response.message}`);
    } catch (caught) {
      if (caught instanceof GlanceIpcError) {
        setError(`${caught.code}: ${caught.message}`);
      } else {
        setError("internal: An unexpected error occurred. Please try again.");
      }
    }
  }

  return (
    <main>
      <h1>Glance</h1>
      <p>THIS APP CAPTURES THE SCREENSHOT</p>

      <form onSubmit={handleSubmit}>
        <label htmlFor="ipc-message">IPC test message</label>
        <input
          id="ipc-message"
          value={message}
          onChange={(event) => setMessage(event.currentTarget.value)}
          placeholder="Enter a message..."
        />
        <button type="submit">Test IPC</button>
      </form>

      {result !== null && <p role="status">{result}</p>}
      {error !== null && <p role="alert">{error}</p>}
    </main>
  );
}

export default App;
