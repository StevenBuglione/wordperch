import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../domain/chat_attachment.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/wp_glyph.dart';
import '../cover_slot.dart';
import '../i18n/language.dart';
import '../library_session.dart';

class CoverThumb extends StatelessWidget {
  const CoverThumb(this.session, this.book, this.height, {super.key});
  final LibrarySession session;
  final String book;
  final double height;

  @override
  Widget build(BuildContext context) => CoverSlot(
    session,
    CoverRef(id: book, title: ''),
    Size(height * .68, height),
    (context, size) => ClipRRect(
      borderRadius: BorderRadius.circular(height * .11),
      child: SizedBox.fromSize(size: size, child: _picture()),
    ),
  );

  Widget _picture() => FutureBuilder(
    future: session.cover(book, (height * 3).round()),
    builder: (context, cover) => cover.data == null
        ? ColoredBox(
            color: Tones.of(context).control,
            child: WpGlyph(
              Icons.menu_book_outlined,
              size: height * .42,
              color: Tones.of(context).secondary,
            ),
          )
        : Image(
            image: ResizeImage(
              cover.data!,
              height: (height * 3).round(),
              policy: ResizeImagePolicy.fit,
            ),
            fit: BoxFit.cover,
            gaplessPlayback: true,
          ),
  );
}

class QuoteMark extends StatelessWidget {
  const QuoteMark(this.size, this.color, {super.key});
  final double size;
  final Color color;

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    child: SizedBox(
      width: size,
      height: size,
      child: OverflowBox(
        maxHeight: size * 3,
        child: Transform.translate(
          offset: Offset(0, size * .46),
          child: Text(
            '“',
            textScaler: TextScaler.noScaling,
            style: type(
              size * 2,
              book: true,
              weight: FontWeight.w600,
              color: color,
              height: 1,
            ),
          ),
        ),
      ),
    ),
  );
}

class ContextChip extends StatelessWidget {
  const ContextChip({
    required this.title,
    required this.remove,
    this.scope,
    this.leading,
    this.serif = false,
    super.key,
  });
  final String title;
  final String? scope;
  final Widget? leading;
  final bool serif;
  final VoidCallback? remove;

  static double heightOf(BuildContext context) =>
      14 + MediaQuery.textScalerOf(context).scale(15) * 1.5;

  static const _usual = 262.0, _around = 109.0;

  double _widest(BuildContext context) =>
      scope == context.words.composerUpToHere
      ? (330 * MediaQuery.textScalerOf(context).scale(10) / 10).clamp(
          _usual,
          math.max(_usual, MediaQuery.sizeOf(context).width - 60),
        )
      : _usual;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context), widest = _widest(context);
    return Container(
      height: heightOf(context),
      constraints: BoxConstraints(maxWidth: widest),
      decoration: BoxDecoration(
        color: tone.ink.withValues(alpha: tone == Tones.paper ? .07 : .11),
        borderRadius: BorderRadius.circular(13),
      ),
      padding: EdgeInsetsDirectional.only(
        start: leading == null ? 12 : 6,
        end: remove == null ? 12 : 0,
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (leading case final mark?) ...[mark, gap(8)],
          Flexible(
            child: text(
              title,
              serif ? onPhone(context, 17, 16) : 15,
              book: serif,
              weight: serif ? FontWeight.w400 : FontWeight.w500,
              tracking: serif ? 0 : -.2,
              lines: 1,
            ),
          ),
          if (scope case final note?) ...[
            gap(7),
            ConstrainedBox(
              constraints: BoxConstraints(maxWidth: widest - _around),
              child: text(
                note,
                14,
                color: muted,
                lines: 1,
                tracking: -.1,
                phone: PhoneText.note,
              ),
            ),
          ],
          if (remove case final run?)
            Semantics(
              button: true,
              label: context.words.composerRemove(title),
              excludeSemantics: true,
              child: GestureDetector(
                behavior: HitTestBehavior.opaque,
                onTap: run,
                child: SizedBox(
                  width: 34,
                  height: double.infinity,
                  child: Center(
                    child: WpGlyph(
                      Icons.close_rounded,
                      size: 14,
                      color: tone.secondary,
                    ),
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }
}

class AttachmentChip extends StatelessWidget {
  const AttachmentChip(this.item, this.session, {this.remove, super.key});
  final ChatAttachment item;
  final LibrarySession session;
  final VoidCallback? remove;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    Widget mark(IconData icon) => Padding(
      padding: const EdgeInsetsDirectional.only(start: 5),
      child: WpGlyph(icon, size: 17, color: tone.secondary),
    );
    return ContextChip(
      title: item.kind == AttachmentKind.paste
          ? context.words.composerPasted
          : item.title,
      scope: item.kind == AttachmentKind.paste
          ? context.words.composerPastedWords(item.wordCount)
          : item.kind == AttachmentKind.picture
          ? null
          : item.scope,
      serif: item.quoted,
      remove: remove,
      leading: switch (item.kind) {
        AttachmentKind.passage => Padding(
          padding: const EdgeInsetsDirectional.only(start: 5),
          child: QuoteMark(16, tone.secondary),
        ),
        AttachmentKind.highlight => mark(Icons.highlight_outlined),
        AttachmentKind.picture => mark(Icons.edit_note),
        AttachmentKind.paste => mark(Icons.short_text_rounded),
        AttachmentKind.photo => mark(Icons.image_outlined),
        AttachmentKind.file => mark(Icons.folder_outlined),
        AttachmentKind.book =>
          item.book == null
              ? mark(Icons.menu_book_outlined)
              : CoverThumb(session, item.book!, 26),
      },
    );
  }
}

class SideFade extends StatefulWidget {
  const SideFade(this.child, {this.reach = 26, super.key});
  final Widget child;
  final double reach;

  @override
  State<SideFade> createState() => _SideFadeState();
}

class _SideFadeState extends State<SideFade> {
  double before = 0, after = 0;

  bool measured(ScrollMetrics at) {
    final start = (at.extentBefore / widget.reach).clamp(0.0, 1.0);
    final end = (at.extentAfter / widget.reach).clamp(0.0, 1.0);
    if (start == before && end == after) return false;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      setState(() {
        before = start;
        after = end;
      });
    });
    return false;
  }

  @override
  Widget build(BuildContext context) =>
      NotificationListener<ScrollMetricsNotification>(
        onNotification: (note) => measured(note.metrics),
        child: NotificationListener<ScrollUpdateNotification>(
          onNotification: (note) => measured(note.metrics),
          child: ShaderMask(
            blendMode: BlendMode.dstIn,
            shaderCallback: (area) {
              final edge = (widget.reach / area.width).clamp(0.0, .4);
              final ltr = Directionality.of(context) == TextDirection.ltr;
              final left = ltr ? before : after, right = ltr ? after : before;
              Color shade(double away) =>
                  Colors.black.withValues(alpha: 1 - away);
              return LinearGradient(
                colors: [shade(left), Colors.black, Colors.black, shade(right)],
                stops: [0, edge, 1 - edge, 1],
              ).createShader(area);
            },
            child: widget.child,
          ),
        ),
      );
}
