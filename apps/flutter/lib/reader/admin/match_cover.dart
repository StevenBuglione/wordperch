import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../data/cover_size.dart';
import '../../data/same_books.dart';
import '../artwork.dart';
import '../listening/heard_mark.dart';
import 'common.dart';

const _large = 120.0;

class MatchCover extends StatefulWidget {
  const MatchCover(this.api, this.book, this.room, {super.key});
  final Api api;
  final MatchBook book;
  final Size room;

  @override
  State<MatchCover> createState() => _MatchCoverState();
}

class _MatchCoverState extends State<MatchCover> {
  late Future<MemoryImage?> _found = _load();

  @override
  void didUpdateWidget(MatchCover old) {
    super.didUpdateWidget(old);
    if (old.book.work != widget.book.work) _found = _load();
  }

  Future<MemoryImage?> _load() async {
    try {
      final wide = widget.room.width * MediaQuery.devicePixelRatioOf(context);
      final (:bytes, size: _) = await Catalog(
        widget.api,
      ).coverAt(widget.book.work, CoverSize.atLeast(wide.ceil()));
      return bytes == null || bytes.isEmpty ? null : MemoryImage(bytes);
    } on Object {
      return null;
    }
  }

  @override
  Widget build(BuildContext context) {
    final MatchCover(:book, :room) = widget;
    final recorded = book.recording ?? false;
    final width = recorded
        ? room.shortestSide
        : (room.height * .675).clamp(0.0, room.width);
    final plain = SizedBox(
      width: width,
      height: recorded ? width : width / .675,
      child: PlainCover(book.title, width, author: book.writers?.firstOrNull),
    );
    return SizedBox.fromSize(
      size: room,
      child: Align(
        alignment: Alignment.bottomCenter,
        child: FutureBuilder(
          future: _found,
          builder: (context, state) => ExcludeSemantics(
            child: ClipRRect(
              borderRadius: BorderRadius.circular(room.height * .037),
              child: switch (state.data) {
                final cover? => Stack(
                  children: [
                    Image(
                      image: cover,
                      gaplessPlayback: true,
                      errorBuilder: (_, _, _) => plain,
                    ),
                    if (recorded && width >= 40 && width < _large)
                      PositionedDirectional(
                        end: width * .05,
                        bottom: width * .05,
                        child: HeardMark(width),
                      ),
                  ],
                ),
                null => plain,
              },
            ),
          ),
        ),
      ),
    );
  }
}
