- **Logging or returning a secret.** Never log, print or put in an error a credential, an API key, a token or a URL that
  carries one.
- **Reaching past the plugin API.** A package may import only `wordperch:plugin/*`. There is no WASI: no files, sockets,
  environment or threads. The server refuses a package that imports anything else.
- **Using real data in tests.** Real books, accounts and keys are forbidden. Use synthetic data and recorded answers.
