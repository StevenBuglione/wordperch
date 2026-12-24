import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../kit.dart';
import '../../ui/ground.dart';
import '../../ui/paper_glow.dart';
import '../artwork.dart';
import '../composer/book_tint.dart';
import '../library_session.dart';
import '../phone_chrome.dart';

class RoomLight extends StatelessWidget {
  const RoomLight(this.session, this.book, {this.reach = .5, super.key});
  final LibrarySession session;
  final String? book;
  final double reach;

  @override
  Widget build(BuildContext context) {
    final edge = PhoneChrome.backgroundOf(context);
    final tone = Tones.of(context);
    final canvas = tone.navigationCanvas;
    final id = book;
    return Positioned(
      top: -edge.top,
      bottom: -edge.bottom,
      left: -edge.left,
      right: -edge.right,
      child: IgnorePointer(
        child: ToneGround(
          canvas,
          child: id == null
              ? null
              : AnimatedSwitcher(
                  duration: motion(context, 620),
                  child: Stack(
                    key: ValueKey(id),
                    fit: StackFit.expand,
                    children: [
                      if (tone == Tones.paper)
                        BookTint(session, id, (_, colors) => PaperGlow(colors))
                      else
                        BookLight(
                          session,
                          CatalogBook.fromJson({
                            'id': id,
                            'title': '',
                            'library': '',
                          }),
                          const SizedBox.expand(),
                          navigation: true,
                          dim: .18,
                        ),
                      DecoratedBox(
                        decoration: BoxDecoration(
                          gradient: LinearGradient(
                            begin: Alignment.topCenter,
                            end: Alignment.bottomCenter,
                            stops: [0, reach * .45, reach],
                            colors: [
                              canvas.withValues(alpha: .18),
                              canvas.withValues(alpha: .5),
                              canvas,
                            ],
                          ),
                        ),
                      ),
                    ],
                  ),
                ),
        ),
      ),
    );
  }
}

class ChatsLight extends StatefulWidget {
  const ChatsLight(this.session, this.books, {super.key});
  final LibrarySession session;
  final List<String> books;

  @override
  State<ChatsLight> createState() => _ChatsLightState();
}

class _ChatsLightState extends State<ChatsLight> {
  late String? shown = widget.books.firstOrNull;
  int request = 0;

  @override
  void initState() {
    super.initState();
    unawaited(_look());
  }

  @override
  void didUpdateWidget(ChatsLight old) {
    super.didUpdateWidget(old);
    if (listEquals(old.books, widget.books)) return;
    if (old.books.firstOrNull != widget.books.firstOrNull) {
      shown = widget.books.firstOrNull;
    }
    unawaited(_look());
  }

  Future<void> _look() async {
    final turn = ++request;
    for (final book in widget.books) {
      final cover = await widget.session.cover(book);
      if (!mounted || turn != request) return;
      if (cover == null) continue;
      if (book != shown) setState(() => shown = book);
      return;
    }
  }

  @override
  Widget build(BuildContext context) => RoomLight(widget.session, shown);
}
