import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/adding/facts.dart';
import '../../data/adding/files.dart';
import '../../data/adding/queue.dart';
import '../../data/browse.dart' show GroupType;
import '../../data/catalog.dart';
import '../../domain/arrival.dart';
import '../admin/common.dart' show confirm;
import '../collection_chrome.dart';
import '../collection_page.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../shelves.dart';
import 'details.dart';
import 'flight.dart';
import 'words.dart';

class AddingDesk {
  const AddingDesk(this.session, this.queue, this.open, this.read);
  AddingDesk.inBook(this.session, this.queue) : open = _stay, read = _stay;
  static void _stay(Object _) {}
  final LibrarySession session;
  final AddingQueue queue;
  final BookAction open, read;

  void add(BuildContext context) => unawaited(
    attempt(context, () async {
      final chosen = await queue.files.choose();
      if (chosen.isEmpty) return;
      if (context.mounted) _toTop(context);
      await queue.add(chosen);
    }),
  );

  void _toTop(BuildContext context) {
    ScrollPosition? found;
    void look(Element element) {
      if (found != null) return;
      if (element case StatefulElement(
        :final ScrollableState state,
      ) when state.position.axis == Axis.vertical) {
        found = state.position;
        return;
      }
      element.visitChildElements(look);
    }

    context.visitChildElements(look);
    final page = found;
    if (page == null || page.pixels <= 0) return;
    if (MediaQuery.disableAnimationsOf(context)) return page.jumpTo(0);
    unawaited(
      page.animateTo(
        0,
        duration: const Duration(milliseconds: 420),
        curve: Curves.easeOutCubic,
      ),
    );
  }

  void readBook(BuildContext context, NewBook book) => unawaited(
    attempt(context, () async {
      final found = await session.catalog.book(book.id);
      if (!context.mounted) return;
      unawaited(queue.opened(book.id));
      read(found);
    }),
  );

  void follow(BuildContext context, Said line, {NewBook? book, Rect? from}) {
    final place = line.leads;
    if (place == null) return;
    if (book != null && from != null && place.type == GroupType.series) {
      flyToSeries(context, session, coverOf(book), from);
    }
    unawaited(showGroup(context, session, open, place.type, place.id));
  }

  void stop(Iterable<Arrival> arrivals) =>
      unawaited(queue.stop([for (final item in arrivals) item.key]));

  void undo(BuildContext context, Arrival arrival) =>
      unawaited(attempt(context, () => queue.undo(arrival.key)));

  Future<void> letAiLook(BuildContext context, {required bool on}) async {
    final page = ModalRoute.of(context)?.subtreeContext ?? context;
    final words = context.words;
    final done = await attempt(page, () => queue.letAiLook(on: on));
    if (!done || !page.mounted) return;
    toast(page, on ? words.addingAiLooking : words.addingAiDeclined);
  }

  void share(BuildContext context, Arrival arrival, {required bool everyone}) =>
      unawaited(
        attempt(context, () => queue.show(arrival.key, everyone: everyone)),
      );

  void tryAgain(BuildContext context, Arrival arrival) => unawaited(
    attempt(context, () async {
      if (queue.holds(arrival.key)) return queue.retry(arrival.key);
      final file = await _one();
      if (file != null) await queue.retry(arrival.key, file);
    }),
  );

  void goOn(BuildContext context, Arrival arrival) => unawaited(
    attempt(context, () async {
      final file = await _one();
      if (file == null || await queue.resume(arrival.key, file)) return;
      if (context.mounted) {
        toast(context, context.words.addingOtherFile(arrival.file));
      }
    }),
  );

  Future<AddingFile?> _one() async =>
      (await queue.files.choose(several: false)).firstOrNull;

  Future<bool> remove(BuildContext context, Arrival arrival) async {
    final words = context.words;
    final sure = await confirm(
      context,
      words.addingRemoveAsk(arrival.book?.title ?? arrival.name),
      arrival.private ? words.addingRemoveYours : words.addingRemoveShared,
      words.commonRemove,
      destructive: true,
    );
    if (!sure || !context.mounted) return false;
    return attempt(context, () => queue.remove(arrival.key));
  }

  Future<bool> details(BuildContext context, Arrival arrival) async {
    final book = arrival.book;
    if (book == null) return false;
    return showBookDetails(
      context,
      session,
      coverOf(book),
      ArrivalFacts(queue, arrival.key),
      arrival: (desk: this, key: arrival.key),
    );
  }
}

Future<bool> showBookDetails(
  BuildContext context,
  LibrarySession session,
  CoverRef book,
  FactDesk facts, {
  DetailsArrival? arrival,
}) async =>
    await showPage<bool>(
      context,
      CollectionDock.browse(
        context,
        BookDetailsPage(session, book, facts, arrival: arrival),
      ),
      location: ReaderLocation([
        'library',
        'details',
        book.id,
      ], context.words.addingDetails),
    ) ??
    false;
