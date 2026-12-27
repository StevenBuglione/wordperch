import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../domain/chat_shelf.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../artwork.dart';
import '../cover_slot.dart';
import '../library_session.dart';

const jacket = 1 / .704;

class ChatCover extends StatelessWidget {
  const ChatCover(
    this.session,
    this.book,
    this.width, {
    this.flat = false,
    super.key,
  });
  final bool flat;
  final LibrarySession session;
  final ChatVolume book;
  final double width;

  @override
  Widget build(BuildContext context) {
    final height = width * jacket;
    if (book.id case final id? when width >= 90) {
      return BookCover(
        session,
        CatalogBook.fromJson({'id': id, 'title': book.title, 'library': ''}),
        height,
        lifted: true,
        alignment: displayOf(context).roomy
            ? AlignmentDirectional.centerStart.resolve(
                Directionality.of(context),
              )
            : Alignment.center,
      );
    }
    final id = book.id;
    final room = Size(width, height);
    if (id == null) return _small(room);
    return CoverSlot(
      session,
      CoverRef(id: id, title: book.title),
      room,
      (context, size) => _small(size),
    );
  }

  Widget _small(Size size) {
    final corner = BorderRadius.circular(size.height * .037);
    final plain = PlainCover(book.title, size.width);
    return RepaintBoundary(
      child: ExcludeSemantics(
        child: Container(
          width: size.width,
          height: size.height,
          clipBehavior: Clip.antiAlias,
          decoration: BoxDecoration(
            color: glass,
            borderRadius: corner,
            boxShadow: [
              if (!flat)
                BoxShadow(
                  color: const Color(0x55000000),
                  offset: Offset(0, width * .05),
                  blurRadius: width * .12,
                ),
            ],
          ),
          child: book.id == null
              ? plain
              : CoverImage(
                  session,
                  book.id!,
                  width: size.width,
                  height: size.height,
                  fallback: plain,
                  reveal: true,
                ),
        ),
      ),
    );
  }
}

class CoverFan extends StatelessWidget {
  const CoverFan(
    this.session,
    this.books,
    this.width, {
    this.flat = false,
    super.key,
  });
  final bool flat;
  final LibrarySession session;
  final List<ChatVolume> books;
  final double width;

  @override
  Widget build(BuildContext context) {
    final shown = books.take(3).toList();
    final count = shown.length;
    if (count == 1) {
      return ChatCover(session, shown.first, width, flat: flat);
    }
    final each = width * (count == 2 ? .8 : .72);
    final height = width * jacket;
    return SizedBox(
      width: width,
      height: height,
      child: Stack(
        clipBehavior: Clip.none,
        children: [
          for (final (i, book) in shown.indexed.toList().reversed)
            Positioned(
              left: i * (width - each) / (count - 1),
              top:
                  (height - each * jacket) / 2 -
                  (width * .04) * (i - (count - 1) / 2),
              child: ChatCover(session, book, each, flat: flat),
            ),
        ],
      ),
    );
  }
}

class CoverSpread extends StatelessWidget {
  const CoverSpread(this.session, this.books, this.width, {super.key});
  final LibrarySession session;
  final List<ChatVolume> books;
  final double width;

  @override
  Widget build(BuildContext context) => SizedBox(
    width: width * 2.4,
    height: width * jacket + 16,
    child: Stack(
      alignment: Alignment.center,
      clipBehavior: Clip.none,
      children: [
        for (final (i, book) in books.take(3).indexed.toList().reversed)
          TweenAnimationBuilder<double>(
            key: ValueKey(book.id ?? book.title),
            tween: Tween(begin: 0, end: 1),
            duration: motion(context, 620),
            curve: const Cubic(.2, .9, .2, 1),
            builder: (context, t, cover) {
              final side = i == 0 ? 0.0 : (i == 1 ? -1.0 : 1.0);
              return Transform.translate(
                offset: Offset(side * width * .62 * t, i == 0 ? 0 : 7 * t),
                child: Transform.rotate(angle: side * .1 * t, child: cover),
              );
            },
            child: ChatCover(session, book, i == 0 ? width : width * .86),
          ),
      ],
    ),
  );
}
