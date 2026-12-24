import '../../data/api.dart';
import 'one_task.dart';

class WholeMaking extends OneTask {
  WholeMaking(super.session, this.book);
  final String book;

  bool get offered => session.pages.lastJournal(book)?.canMakeOnePage ?? false;

  Future<void> look() async {
    try {
      await session.pages.journal(book);
      tell();
    } on ApiFailure catch (_) {}
  }

  Future<bool> make() =>
      run((operation) => session.pages.remote.onePage(book, operation));
}
