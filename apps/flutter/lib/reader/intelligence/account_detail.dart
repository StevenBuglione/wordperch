import 'package:material_ui/material_ui.dart';

import '../../data/ai_accounts.dart';
import '../../data/free_models.dart';
import '../../data/reading_models.dart';
import '../../data/spending.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../account_controls.dart' show confirmChange;
import '../chat/terms.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../panel_row.dart';
import '../settings/heading.dart';
import '../settings/pane.dart';
import 'account_question.dart';
import 'account_words.dart';
import 'consent.dart';
import 'left_access.dart';
import 'model_controls.dart';
import 'phone_account.dart';
import 'sign_in.dart';
import 'sign_in_history.dart';

Future<bool> openAiAccount(
  BuildContext context,
  LibrarySession session,
  String id,
) async {
  final store = AiAccounts(session.api, session.reader.id);
  final list = await store.list();
  if (!context.mounted || ModalRoute.isCurrentOf(context) == false) return true;
  final account = list.find(id);
  if (account == null || !list.personal || !account.available) return false;
  await openPreference<void>(
    context,
    AccountDetail(store, id, session.reader.name, list),
  );
  return true;
}

class AccountDetail extends StatefulWidget {
  const AccountDetail(
    this.remote,
    this.id,
    this.reader,
    this.initial, {
    super.key,
  });
  final AiAccounts remote;
  final String id, reader;
  final AccountList initial;
  @override
  State<AccountDetail> createState() => _AccountDetailState();
}

class _AccountDetailState extends State<AccountDetail> {
  late AccountList list = widget.initial;
  bool busy = false;
  Retold? noticeSaid;
  String? get notice => noticeSaid?.call(shownWords);
  Future<void> refresh() async {
    final latest = await widget.remote.list();
    if (mounted) setState(() => list = latest);
  }

  Future<void> change(
    AiAccount a, {
    bool remove = false,
    bool qr = false,
  }) async {
    if (busy || !mounted || (!list.personal && !qr)) return;
    setState(() {
      busy = true;
      noticeSaid = null;
    });
    try {
      if (remove) {
        final confirmed = await confirmChange(
          context,
          (w) => '${a.removal(w)} · ${a.label}?',
          (w) => a.key
              ? w.aiAccountRemoveKeyNote(a.accessPage.host)
              : w.aiAccountDisconnectNote(a.accessPage.host),
          (w) => a.removal(w),
        );
        if (!mounted || !confirmed) return;
        final result = await widget.remote.disconnect(a);
        if (!mounted) return;
        noticeSaid = (w) => a.ended(w, result);
      } else {
        final ok = await connectAccount(
          context,
          widget.remote,
          a,
          widget.reader,
          qrOnly: qr,
        );
        if (!mounted || !ok) return;
        if (list.personal &&
            (a.id == 'openai' ||
                a.id == 'openrouter' && list.freeOnly == false)) {
          await promptForKey(
            context,
            Spending(widget.remote.api, widget.remote.reader),
            a.id,
          );
        } else if (a.id == 'openrouter' &&
            list.personal &&
            list.freeOnly == true) {
          await reviewTerms(
            context,
            FreeModels(widget.remote.api, widget.remote.reader),
          );
        }
      }
      if (mounted) await refresh();
    } on Object catch (e) {
      noticeSaid = (_) => humanError(e);
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final a = list.find(widget.id);
    if (a == null) {
      return Subpage(
        (w) => w.settingsAccount,
        Notice(context.words.clientThisAccountIsNoLongerOffered),
      );
    }
    if (displayOf(context).mobile) {
      return PhoneAccountPage(
        a,
        remote: widget.remote,
        list: list,
        busy: busy,
        notice: notice,
        refresh: refresh,
        connect: () => change(a),
        scan: () => change(a, qr: true),
        disconnect: () => change(a, remove: true),
        answer: () async {
          await askQuestion(context, widget.remote, a);
          if (mounted) await refresh();
        },
      );
    }
    final tv = displayOf(context).couch || !list.personal;
    return Subpage(
      (_) => a.label,
      Align(
        alignment: Alignment.topCenter,
        child: ConstrainedBox(
          constraints: BoxConstraints(
            maxWidth: tv ? 1100 : settingsColumn(context, 680),
          ),
          child: ListView(
            padding: const EdgeInsets.all(18),
            children: [
              PanelRow(
                ListTile(
                  title: Text(context.words.settingsAccount),
                  subtitle: Text(a.status(context.words)),
                ),
              ),
              if (busy) const LinearProgressIndicator(),
              if (notice != null)
                Semantics(
                  liveRegion: true,
                  child: text(
                    notice!,
                    16,
                    color: Tones.of(context).notice,
                    phone: PhoneText.body,
                  ),
                ),
              if (!tv) ...leftAccess(widget.remote, list, refresh, only: a.id),
              if (a.available && !tv) ...[
                if (a.canStart || a.key)
                  ListTile(
                    title: Text(
                      a.key && a.linked
                          ? context.words.settingsReplaceKey
                          : a.action(context.words),
                    ),
                    subtitle: Text(a.domain),
                    onTap: busy ? null : () => change(a),
                  ),
                if (a.linked || a.key && a.state == 'needs_sign_in')
                  ListTile(
                    title: Text(a.removal(context.words)),
                    subtitle: Text(context.words.clientOnAllYourDevices),
                    onTap: busy ? null : () => change(a, remove: true),
                  ),
              ],
              if (a.canStart && (tv ? !a.linked : !a.key))
                PanelRow(
                  ListTile(
                    title: Text(context.words.optionsAiScanTitle),
                    leading: const WpGlyph(Icons.qr_code),
                    onTap: busy ? null : () => change(a, qr: true),
                  ),
                ),
              if (!tv && a.available)
                ListTile(
                  title: Text(context.words.settingsOpenNamed(a.label)),
                  subtitle: Text(a.accessPage.host),
                  trailing: const WpGlyph(Icons.open_in_new),
                  onTap: () => openProvider(context, a.accessPage),
                ),
              if (!tv && a.available)
                ModelControls(
                  ReadingModels(widget.remote.api, widget.remote.reader),
                  account: a,
                  key: ObjectKey(list),
                ),
              if (a.cost != null)
                PanelRow(
                  ListTile(
                    title: Text(context.words.settingsWhoPays),
                    subtitle: Text(a.cost!),
                  ),
                ),
              if (a.privacy != null)
                PanelRow(
                  ListTile(
                    title: Text(context.words.settingsWhatItReceives),
                    subtitle: Text(a.privacy!),
                  ),
                ),
              if (!tv) SignInHistory(a),
            ],
          ),
        ),
      ),
    );
  }
}
