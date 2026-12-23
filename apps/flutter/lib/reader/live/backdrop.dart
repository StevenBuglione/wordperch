import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../kit.dart';
import '../../ui/cover_tint.dart';
import '../../ui/ground.dart';
import '../../ui/paper_glow.dart';
import '../artwork.dart';
import '../library_session.dart';

class LiveBackdrop extends StatefulWidget {
  const LiveBackdrop(
    this.session,
    this.book, {
    required this.tint,
    required this.cover,
    required this.grounds,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook? book;
  final CoverTint tint;
  final ImageProvider? cover;
  final bool grounds;

  @override
  State<LiveBackdrop> createState() => _LiveBackdropState();
}

class _LiveBackdropState extends State<LiveBackdrop> {
  Object? drawn;
  Widget? art;

  Widget _art(BuildContext context) {
    final tone = Tones.of(context);
    final paper = tone == Tones.paper;
    final now = (
      widget.book?.id,
      paper ? widget.tint : null,
      widget.cover,
      tone,
      MediaQuery.sizeOf(context),
      MediaQuery.highContrastOf(context),
    );
    if (now == drawn) return art!;
    drawn = now;
    return art = RepaintBoundary(
      child: Stack(
        fit: StackFit.expand,
        children: [
          ColoredBox(color: tone.navigationCanvas),
          BookLight(
            widget.session,
            widget.book,
            const SizedBox.expand(),
            navigation: true,
            dim: .1,
          ),
          if (paper) PaperGlow(widget.tint),
          ColoredBox(
            color: tone.navigationCanvas.withValues(alpha: paper ? .3 : .52),
          ),
        ],
      ),
    );
  }

  @override
  Widget build(BuildContext context) => Stack(
    fit: StackFit.expand,
    children: [
      _art(context),
      if (widget.grounds)
        Grounded(
          PlainGround.of(Tones.of(context).navigationCanvas),
          child: const SizedBox.expand(),
        ),
    ],
  );
}
