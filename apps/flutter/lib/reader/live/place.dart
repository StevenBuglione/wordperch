import 'dart:math' as math;

import '../../data/edition.dart';
import '../composer/desk.dart';
import '../voice/conversation.dart';

Future<Passage> talkPlace(ChatDesk desk, String book) async {
  final open = desk.session.pageOf(book);
  if (open != null) {
    return (bookId: book, href: open.href, offset: open.offset);
  }
  final ready = desk.session.readingSpot.value?.ready;
  if (ready != null && ready.bookId == book) {
    return (bookId: book, href: ready.href, offset: ready.offset);
  }
  final editions = Editions(desk.session.api);
  final edition = await editions.prepare(book, opening: false);
  final last = math.max(0, edition.chapters.length - 1);
  final at = math.min(last, math.max(0, (desk.chapter ?? 1) - 1));
  return (bookId: book, href: edition.chapters[at], offset: 0);
}
