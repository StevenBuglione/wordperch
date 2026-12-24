import 'package:material_ui/material_ui.dart';

import '../../data/ai_accounts.dart';
import '../../data/free_models.dart';
import '../../data/remote.dart';
import '../../data/spending.dart';
import '../../domain/activity.dart';
import '../book_actions.dart';
import '../chat/terms.dart';
import '../components.dart';
import '../finished_book.dart';
import '../library_session.dart';
import '../remote_screen.dart';
import '../settings/heading.dart';
import 'account_detail.dart';
import 'accounts.dart';
import 'consent.dart';

Future<void> reviewJob(
  BuildContext context,
  LibrarySession session,
  ActivityJob? job,
) async {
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
        await openPreference<void>(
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
  await openPreference<void>(
    context,
    IntelligenceAccounts(session),
    location: const ReaderLocation([
      'settings',
      'intelligence',
    ], 'Intelligence'),
  );
}
