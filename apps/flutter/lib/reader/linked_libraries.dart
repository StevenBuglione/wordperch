import 'package:material_ui/material_ui.dart';

import '../data/reader_account.dart';
import '../data/vault.dart';
import '../kit.dart';
import '../ui/leave_page.dart';
import '../ui/takes_keyboard.dart';
import '../ui/wp_glyph.dart';
import 'account_controls.dart';
import 'components.dart';
import 'connections/credentials.dart' show connectReaderLibrary;
import 'i18n/language.dart';
import 'library_session.dart';
import 'settings/phone_rows.dart';

Future<void> linkLibrariesAgain(
  BuildContext context,
  LibrarySession session,
) async {
  final linked = await showPage<bool>(
    context,
    LibraryAccounts(session, returnOnLink: true),
  );
  if (linked ?? false) session.refresh();
}

class LibraryAccounts extends StatelessWidget {
  const LibraryAccounts(this.session, {this.returnOnLink = false, super.key});
  final bool returnOnLink;
  final LibrarySession session;
  @override
  Widget build(BuildContext context) {
    final account = session.account;
    late final primary = ReaderVault(session.api, session.reader.id).list();
    return AccountPanel<List<LinkedLibrary>>(
      context.words.settingsYourLibraries,
      account.libraries,
      (context, list, update) {
        return ListView(
          padding: flowInsets(context, const EdgeInsets.all(20)),
          children: [
            Padding(
              padding: const EdgeInsetsDirectional.fromSTEB(20, 0, 18, 18),
              child: text(
                context.words.clientLinkYourOwnAccountToSeeIts,
                PhoneType.detail,
                color: muted,
                height: 1.3,
              ),
            ),
            FutureBuilder<VaultList>(
              future: primary,
              builder: (context, snapshot) {
                final shownByPhone = displayOf(context).mobile && !returnOnLink;
                if (snapshot.data?.acceptsKavita == true && !shownByPhone) {
                  return AccountGroup('Kavita', [
                    PhoneRow(
                      snapshot.data?.kavita == null
                          ? context.words.kavitaConnect
                          : context.words.kavitaReconnect,
                      leading: const WpGlyph(Icons.key),
                      onTap: () async {
                        if (await connectReaderLibrary(context, session) &&
                            context.mounted) {
                          if (returnOnLink) {
                            leavePage(context, true);
                          } else {
                            session.refresh();
                            await update(account.libraries);
                          }
                        }
                      },
                    ),
                  ]);
                }
                if ((list.isEmpty || snapshot.hasError) &&
                    snapshot.connectionState == ConnectionState.done) {
                  return Text(
                    snapshot.hasError
                        ? humanError(snapshot.error!)
                        : context
                              .words
                              .clientThereAreNoAdditionalLibrariesToConnect,
                  );
                }
                return const SizedBox.shrink();
              },
            ),
            for (final row in list)
              AccountGroup(row.name, [
                PhoneRow(
                  switch (row.state) {
                    'linked' =>
                      row.account ?? context.words.settingsKeyConnected,
                    'needs_relink' => context.words.connectRelinkLibrary,
                    _ => context.words.connectLinkLibrary,
                  },
                  leading: WpGlyph(
                    row.state == 'linked'
                        ? Icons.link
                        : Icons.library_books_outlined,
                  ),
                  onTap: () async {
                    final result = await showPanel<List<LinkedLibrary>>(
                      context,
                      _LinkForm(account, row),
                    );
                    if (result == null) return;
                    session.sendWaiting();
                    await update(() async => result);
                    if (returnOnLink && context.mounted) {
                      leavePage(context, true);
                    } else {
                      session.refresh();
                    }
                  },
                ),
                if (row.state != 'not_linked')
                  PhoneRow(
                    context.words.settingsDisconnect,
                    leading: WpGlyph(
                      Icons.link_off,
                      color: destructiveTint(context),
                    ),
                    tint: destructiveTint(context),
                    disclosure: false,
                    onTap: () async {
                      if (await confirmChange(
                        context,
                        (w) => w.settingsDisconnectTitle(row.name),
                        (w) => w.clientItsBooksWillLeaveYourShelvesUntil,
                        (w) => w.settingsDisconnect,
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
  Retold? errorSaid;
  String? get error => errorSaid?.call(shownWords);
  @override
  void dispose() {
    secret.clear();
    secret.dispose();
    super.dispose();
  }

  Future<void> link() async {
    if (busy || secret.text.trim().length < 8) return;
    setState(() {
      busy = true;
      errorSaid = null;
    });
    try {
      final accounts = await holdPage(
        context,
        () => widget.account.link(widget.library.id, secret.text.trim()),
      );
      if (mounted) leavePage(context, accounts);
    } on Object catch (e) {
      if (mounted) {
        setState(() {
          errorSaid = (_) => humanError(e);
          busy = false;
        });
      }
    }
  }

  @override
  Widget build(BuildContext context) => Column(
    mainAxisSize: MainAxisSize.min,
    children: [
      text(widget.library.name, 22, bold: true, phone: PhoneText.lead),
      gap(10),
      text(
        context.words.clientYourReadingServerStoresThisKeyTo,
        16,
        color: muted,
        phone: PhoneText.second,
      ),
      gap(16),
      TakesKeyboard(
        ready: !busy,
        builder: (focus) => TextField(
          focusNode: focus,
          controller: secret,
          enabled: !busy,
          obscureText: true,
          autocorrect: false,
          enableSuggestions: false,
          enableIMEPersonalizedLearning: false,
          onChanged: (_) => setState(() {}),
          textInputAction: TextInputAction.go,
          onSubmitted: (_) => link(),
          decoration: InputDecoration(
            labelText: context.words.clientLibraryAPIKey,
            errorText: error,
          ),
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
