import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/symbol_view.dart';
import '../corners/capsule.dart';
import '../corners/icons.dart';
import '../corners/middles.dart';
import '../corners/room.dart';
import '../i18n/language.dart';
import '../listen_menu.dart';
import 'heard_book.dart';
import 'heard_words.dart';

class HeardCorners extends StatelessWidget {
  const HeardCorners(
    this.book, {
    required this.close,
    required this.leave,
    this.chapters,
    super.key,
  });
  final HeardBook book;
  final VoidCallback close, leave;
  final VoidCallback? chapters;

  @override
  Widget build(BuildContext context) {
    final room = CornerRoom.of(context), words = context.words;
    Widget round(
      Rect place,
      String name,
      Widget mark,
      void Function(BuildContext) run,
    ) => Positioned.fromRect(
      rect: place,
      child: GlassSurface(
        child: Builder(
          builder: (anchor) => Press(name, () => run(anchor), mark, feel: true),
        ),
      ),
    );
    Widget middle(double at, double width, Widget child) => Positioned(
      left: (room.screen.width - width) / 2,
      width: width,
      top: at - 40,
      height: 80,
      child: Center(child: child),
    );
    return GlassGroup(
      child: Stack(
        fit: StackFit.expand,
        children: [
          if (book.bookLeft(words) case final left? when book.refusal == null)
            middle(room.close.center.dy, room.topWidth, QuietCapsule(left)),
          if (book.refusal == null)
            middle(room.view.center.dy, room.middleWidth, ListenRate(book)),
          round(
            room.close,
            words.clientCloseBook,
            const CornerSymbol(WpSymbol.close),
            (_) => leave(),
          ),
          if (chapters case final open?)
            round(
              room.view,
              words.libraryBookChapters,
              const CornerMark(CornerIcons.contents),
              (_) => open(),
            ),
          if (book.refusal == null)
            round(
              room.more,
              words.readerChromeMore,
              const CornerSymbol(WpSymbol.more),
              (anchor) => unawaited(
                listenTools(anchor, book, book.title, close: close),
              ),
            ),
        ],
      ),
    );
  }
}
