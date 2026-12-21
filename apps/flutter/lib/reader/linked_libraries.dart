import 'package:material_ui/material_ui.dart';

import '../data/reader_account.dart';
import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'account_controls.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'library_session.dart';

class LibraryAccounts extends StatelessWidget {
  const LibraryAccounts(this.session, {super.key});
  final LibrarySession session;
  @override
  Widget build(BuildContext context) {
    final account = session.account;
    return AccountPanel<List<LinkedLibrary>>(
      context.words.settingsYourLibraries,
      account.libraries,
      (context, list, update) {
        if (list.isEmpty) {
          return Notice(
            context.words.clientThereAreNoAdditionalLibrariesToConnect,
          );
        }
        return ListView(
          padding: const EdgeInsets.all(20),
          children: [
            text(
              context.words.clientLinkYourOwnAccountToSeeIts,
              17,
              color: muted,
            ),
            gap(12),
            for (final row in list)
              AccountGroup(row.name, [
                ListTile(
                  title: Text(switch (row.state) {
                    'linked' => row.account ?? 'Connected',
                    'needs_relink' => 'Reconnect this library',
                    _ => 'Connect library',
                  }),
                  leading: WpGlyph(
                    row.state == 'linked'
                        ? Icons.link
                        : Icons.library_books_outlined,
                  ),
                  trailing: const WpGlyph(Icons.chevron_right),
                  onTap: () async {
                    final result = await showPanel<List<LinkedLibrary>>(
                      context,
                      _LinkForm(account, row),
                    );
                    if (result == null) return;
                    await update(() async => result);
                    session.refresh();
                  },
                ),
                if (row.state != 'not_linked')
                  ListTile(
                    title: Text(context.words.settingsDisconnect),
                    leading: const Icon(Icons.link_off),
                    onTap: () async {
                      if (await confirmChange(
                        context,
                        'Disconnect ${row.name}?',
                        context.words.clientItsBooksWillLeaveYourShelvesUntil,
                        context.words.settingsDisconnect,
                      )) {
                        await update(() async {
                          final next = await account.unlink(row.id);
                          session.refresh();
                          return next;
                        });
                      }
                    },
                  ),
              ]),
          ],
        );
      },
    );
  }
}

class _LinkForm extends StatefulWidget {
  const _LinkForm(this.account, this.library);
  final ReaderAccount account;
  final LinkedLibrary library;
  @override
  State<_LinkForm> createState() => _LinkFormState();
}

class _LinkFormState extends State<_LinkForm> {
  final secret = TextEditingController();
  bool busy = false;
  String? error;
  @override
  void dispose() {
    secret.dispose();
    super.dispose();
  }

  Future<void> link() async {
    if (busy || secret.text.trim().length < 8) return;
    setState(() {
      busy = true;
      error = null;
    });
    try {
      final accounts = await widget.account.link(
        widget.library.id,
        secret.text,
      );
      if (mounted) Navigator.pop(context, accounts);
    } on Object catch (e) {
      if (mounted) {
        setState(() {
          error = humanError(e);
          busy = false;
        });
      }
    }
  }

  @override
  Widget build(BuildContext context) => Column(
    mainAxisSize: MainAxisSize.min,
    children: [
      text(widget.library.name, 22, bold: true),
      gap(10),
      text(
        context.words.clientYourReadingServerStoresThisKeyTo,
        16,
        color: muted,
      ),
      gap(16),
      TextField(
        controller: secret,
        enabled: !busy,
        obscureText: true,
        autocorrect: false,
        enableSuggestions: false,
        enableIMEPersonalizedLearning: false,
        onChanged: (_) => setState(() {}),
        onSubmitted: (_) => link(),
        decoration: InputDecoration(
          labelText: context.words.clientLibraryAPIKey,
          errorText: error,
        ),
      ),
      gap(18),
      FilledButton(
        onPressed: busy || secret.text.trim().length < 8 ? null : link,
        child: Text(
          busy
              ? context.words.optionsAiConnecting
              : context.words.settingsConnect,
        ),
      ),
    ],
  );
}
