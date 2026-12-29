export function HomeScreen() {
  return (
    <div className="home">
      <header className="home-header">
        <div className="home-brand">
          <span className="home-mark" aria-hidden="true">
            <span className="home-mark-core" />
          </span>
          <h1 className="home-wordmark">Glance</h1>
        </div>
        <span className="home-identity">On-device screen understanding</span>
      </header>

      <main className="home-main">
        <section className="home-hero" aria-labelledby="home-hero-title">
          <div className="home-hero-copy">
            <p
              style={{
                margin: "0 0 14px",
                fontSize: 11,
                fontWeight: 650,
                letterSpacing: "0.14em",
                textTransform: "uppercase",
                color: "var(--accent, #7cc7f3)",
                fontFamily: "var(--font-mono, ui-monospace, Menlo, monospace)",
              }}
            >
              Local-first desktop assistant
            </p>
            <h2 id="home-hero-title" className="home-hero-title">
              Your screen.
              <br />
              Understood.
            </h2>
            <p className="home-hero-subtitle">
              See something interesting? Ask Glance.
              <br />
              Your voice and your screen are all it takes.
            </p>
          </div>

          <div className="home-visual" aria-hidden="true">
            <div className="home-visual-halo" />
            <div className="home-visual-ring" />
            <div className="home-visual-orb" />
          </div>
        </section>

        <section className="home-steps" aria-labelledby="home-steps-title">
          <h2 id="home-steps-title" className="home-section-title">
            How Glance works
          </h2>
          <ol className="home-steps-list">
            <li className="home-step">
              <span className="home-step-index">01</span>
              <h3 className="home-step-title">Capture</h3>
              <p className="home-step-text">
                Press <kbd className="home-kbd">⌘</kbd>{" "}
                <kbd className="home-kbd">⇧</kbd>{" "}
                <kbd className="home-kbd">S</kbd> to capture what is on your
                screen.
              </p>
            </li>
            <li className="home-step">
              <span className="home-step-index">02</span>
              <h3 className="home-step-title">Speak</h3>
              <p className="home-step-text">
                Ask your question naturally. Glance listens and transcribes it
                locally.
              </p>
            </li>
            <li className="home-step">
              <span className="home-step-index">03</span>
              <h3 className="home-step-title">Understand</h3>
              <p className="home-step-text">
                Glance reads your screen and answers directly, without sending
                anything off your Mac.
              </p>
            </li>
          </ol>
        </section>

        <section className="home-shortcut" aria-labelledby="home-shortcut-title">
          <div className="home-shortcut-copy">
            <h2 id="home-shortcut-title" className="home-shortcut-title">
              Start anywhere
            </h2>
            <p className="home-shortcut-text">
              Press the global shortcut at any time to begin a new Glance
              interaction.
            </p>
          </div>
          <div className="home-keycaps" aria-label="Command Shift S">
            <kbd className="home-key">⌘</kbd>
            <span className="home-key-plus" aria-hidden="true">
              +
            </span>
            <kbd className="home-key">Shift</kbd>
            <span className="home-key-plus" aria-hidden="true">
              +
            </span>
            <kbd className="home-key">S</kbd>
          </div>
        </section>
      </main>
    </div>
  );
}
