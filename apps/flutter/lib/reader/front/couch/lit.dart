import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../data/cover_size.dart';
import '../../../ui/book_cloth.dart';
import '../../../ui/couch/glow.dart';
import '../../../ui/cover_colors.dart';
import '../../device_style.dart';
import '../../library_session.dart';

abstract final class BookGlow {
  static const settles = Duration(milliseconds: 260);

  static void show(
    BuildContext context,
    LibrarySession session,
    CoverRef book, {
    Duration after = Duration.zero,
    bool picked = false,
  }) {
    if (StyleScope.of(context)?.settings.chrome.enabled('ambient') == false) {
      return;
    }
    CouchStage.glowOf(context)?.show(
      picked ? 'picked:${book.id}' : book.id,
      () => _read(session, book, picked: picked),
      after: after,
    );
  }

  static Future<GlowSource?> _read(
    LibrarySession session,
    CoverRef book, {
    required bool picked,
  }) async {
    final cover = book.drawn
        ? null
        : await session.cover(book.id, CoverSize.tint);
    final cloth = GlowSource.cloth(BookCloth.of(book.title).ground);
    if (cover == null) return cloth;
    final done = Completer<GlowSource>();
    final stream = ResizeImage(
      cover,
      width: 120,
      policy: ResizeImagePolicy.fit,
    ).resolve(ImageConfiguration.empty);
    late final ImageStreamListener listener;
    listener = ImageStreamListener(
      (info, _) async {
        stream.removeListener(listener);
        final colors = await CoverColors.resolve(cover, info.image);
        done.complete(
          colors == null
              ? cloth
              : GlowSource(colors, picked ? null : info.image.clone()),
        );
        info.dispose();
      },
      onError: (_, _) {
        stream.removeListener(listener);
        if (!done.isCompleted) done.complete(cloth);
      },
    );
    stream.addListener(listener);
    return done.future;
  }
}

class BookSky extends StatefulWidget {
  const BookSky(
    this.session,
    this.book, {
    this.veil = 0,
    this.picked = false,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook? book;
  final double veil;
  final bool picked;

  @override
  State<BookSky> createState() => _BookSkyState();
}

class _BookSkyState extends State<BookSky> {
  bool _here = false;

  void _ask() {
    if (widget.book case final book? when _here) {
      BookGlow.show(
        context,
        widget.session,
        CoverRef.of(book),
        picked: widget.picked,
      );
    }
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final here = ModalRoute.isCurrentOf(context) ?? true;
    final arrived = here && !_here;
    _here = here;
    if (arrived) _ask();
  }

  @override
  void didUpdateWidget(BookSky old) {
    super.didUpdateWidget(old);
    if (old.book?.id != widget.book?.id) _ask();
  }

  @override
  Widget build(BuildContext context) => CouchSky(veil: widget.veil);
}
