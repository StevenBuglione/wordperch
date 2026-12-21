import 'package:material_ui/material_ui.dart';

import '../../data/ai_accounts.dart';
import '../../data/free_models.dart';
import '../../data/remote.dart';
import '../../data/spending.dart';
import '../../domain/activity.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../book_actions.dart';
import '../chat/terms.dart';
import '../components.dart';
import '../finished_book.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../remote_screen.dart';
import 'account_detail.dart';
import 'accounts.dart';
import 'activity_panel.dart';
import 'consent.dart';

class ActivityButton extends StatelessWidget {
  const ActivityButton(this.session, this.open, {super.key});
  final LibrarySession session;
  final Future<void> Function(String?) open;

  Future<void> show(BuildContext context) async {
    final feed = session.activity;
    if (feed == null) return;
    final target = await showActivity(context, feed);
    if (!context.mounted ||
        target == null ||
        ModalRoute.isCurrentOf(context) != true) {
      return;
    }
    final job = target.job;
    if (target.action == JobAction.open && job?.thread != null) {
      await open(job!.thread);
      return;
    }
    if (session.api.isDisplay || displayOf(context).couch) return;
    try {
      await review(context, job);
    } on Object catch (e) {
      if (context.mounted) toast(context, humanError(e));
    }
  }

  Future<void> review(BuildContext context, ActivityJob? job) async {
    final api = session.api, reader = session.reader.id;
    switch (job?.refusal.fix) {
      case JobFix.terms:
        await reviewTerms(context, FreeModels(api, reader), fromSettings: true);
        return;
      case JobFix.consent:
        final store = Spending(api, reader);
        final terms = await store.read(job!.account!);
        if (context.mounted && ModalRoute.isCurrentOf(context) == true) {
          await showPanel<void>(context, ConsentPanel(store, terms));
        }
        return;
      case JobFix.book:
        final book = await session.catalog.book(job!.book!);
        if (!context.mounted ||
            ModalRoute.isCurrentOf(context) != true ||
            book.id != job.book) {
          return;
        }
        final result = await showPanel<Object>(
          context,
          BookActions(session, book),
        );
        if (!context.mounted) return;
        if (result == BookMenuResult.finish) {
          await finishBook(context, session, book);
        } else if (result == BookMenuResult.returned) {
          session.refresh();
        } else if (result is RemoteNow) {
          showRemote(context, session, result.id, result.name);
        }
        return;
      case JobFix.account:
        final store = AiAccounts(api, reader);
        final list = await store.list();
        if (!context.mounted || ModalRoute.isCurrentOf(context) != true) return;
        final account = list.find(job!.account!);
        if (account != null && list.personal && account.available) {
          await showPage<void>(
            context,
            AccountDetail(store, account.id, session.reader.name, list),
          );
          return;
        }
      case JobFix.settings:
      case null:
        break;
    }
    if (!context.mounted) return;
    await showPage<void>(
      context,
      IntelligenceAccounts(session),
      location: const ReaderLocation([
        'settings',
        'intelligence',
      ], 'Intelligence'),
    );
  }

  @override
  Widget build(BuildContext context) {
    final feed = session.activity;
    if (feed == null) return const SizedBox.shrink();
    final d = displayOf(context), tv = d.couch;
    final size = tv ? 26.0 : 16.0;
    final tones = Tones.of(context);
    return ListenableBuilder(
      listenable: feed,
      builder: (c, _) {
        final rows = feed.activity;
        if (!rows.visible) return const SizedBox.shrink();
        final live = rows.badge > 0;
        return Semantics(
          container: true,
          liveRegion: true,
          child: Press(
            rows.spoken,
            () => show(context),
            ConstrainedBox(
              constraints: const BoxConstraints(minHeight: 44),
              child: Center(
                child: Container(
                  padding: EdgeInsets.symmetric(
                    horizontal: tv ? 20 : 12,
                    vertical: tv ? 12 : 8,
                  ),
                  decoration: pane(fill: tones.raised),
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    spacing: tv ? 10 : 6,
                    children: [
                      if (live)
                        SizedBox.square(
                          dimension: size,
                          child: CircularProgressIndicator(
                            strokeWidth: 2,
                            color: tones.ink,
                          ),
                        )
                      else
                        WpGlyph(Icons.check, size: size, color: tones.ink),
                      text(
                        live ? '${rows.badge}' : context.words.commonDone,
                        tv ? 24 : 14,
                        bold: true,
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
        );
      },
    );
  }
}
