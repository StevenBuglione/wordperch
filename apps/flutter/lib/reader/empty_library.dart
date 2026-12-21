import 'package:material_ui/material_ui.dart';

import '../data/access.dart';
import '../data/catalog.dart';
import '../data/wordperch_accounts.dart';
import '../kit.dart';
import 'components.dart';
import 'connections/credentials.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'notebook.dart';
import 'owner_page.dart' if (dart.library.js_interop) 'owner_web.dart';
import 'passkey_settings.dart';
import 'provider_sign_in.dart';
import 'reader_exit.dart';
import 'session_host.dart';

class EmptyLibrary extends StatefulWidget {
  const EmptyLibrary(this.access, this.reader, {super.key});
  final Access access;
  final ReaderIdentity reader;

  @override
  State<EmptyLibrary> createState() => _EmptyLibraryState();
}

class _EmptyLibraryState extends State<EmptyLibrary> {
  late final session = LibrarySession(widget.access, widget.reader);
  late final source = WordPerchAccounts(widget.access.api).libraryConfigured();

  Future<void> connect() async {
    final linked = await connectReaderLibrary(context, session);
    if (linked && mounted) SessionHost.finish(context);
  }

  @override
  void dispose() {
    session.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    void reset() => SessionHost.finish(context);
    return Center(
      child: SingleChildScrollView(
        padding: const EdgeInsets.all(24),
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 430),
          child: FutureBuilder<bool>(
            future: session.admin,
            builder: (context, snapshot) {
              final owner = snapshot.data == true;
              return Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Icon(
                    Icons.auto_stories_rounded,
                    color: tone.accent,
                    size: 48,
                  ),
                  gap(20),
                  text(
                    'Welcome, ${widget.reader.name}',
                    29,
                    bold: true,
                    tracking: -.6,
                    align: TextAlign.center,
                  ),
                  gap(12),
                  text(
                    owner
                        ? 'Your reading account is ready. Add a library or invite readers from Administration.'
                        : 'No library is available for this account. Your notebook is still here. Ask the server owner about access.',
                    17,
                    color: tone.secondary,
                    align: TextAlign.center,
                  ),
                  gap(30),
                  FutureBuilder<bool>(
                    future: source,
                    builder: (context, snapshot) => snapshot.data == true
                        ? Padding(
                            padding: const EdgeInsets.only(bottom: 12),
                            child: action(
                              'Connect your Kavita account',
                              Icons.link,
                              connect,
                            ),
                          )
                        : const SizedBox.shrink(),
                  ),
                  if (owner) ...[
                    action(
                      'Administration',
                      Icons.settings_outlined,
                      () => showPage<void>(
                        context,
                        OwnerPage(widget.access, reader: true),
                        location: ReaderLocation.admin,
                      ),
                      primary: true,
                    ),
                    gap(12),
                  ],
                  action(
                    'Open Notebook',
                    Icons.edit_note_rounded,
                    () => showPage<void>(
                      context,
                      Scaffold(
                        appBar: AppBar(title: const Text('Notebook')),
                        body: SafeArea(child: NotebookPage(session)),
                      ),
                    ),
                    primary: !owner,
                  ),
                  gap(12),
                  TextButton(
                    onPressed: reset,
                    child: const Text('Check library access'),
                  ),
                  if (widget.access.browser) ProviderSignIn(widget.access),
                  if (WordPerchAccounts(widget.access.api).passkeys)
                    TextButton(
                      onPressed: () =>
                          PasskeySettings.open(context, widget.access.api),
                      child: const Text('Passkeys'),
                    ),
                  const Divider(),
                  TextButton(
                    onPressed: () => signOutReader(context, session, reset),
                    child: Text(context.words.settingsSignOut),
                  ),
                  TextButton(
                    onPressed: () => signOutReader(
                      context,
                      session,
                      reset,
                      everywhere: true,
                    ),
                    child: const Text('Sign out everywhere'),
                  ),
                ],
              );
            },
          ),
        ),
      ),
    );
  }
}
