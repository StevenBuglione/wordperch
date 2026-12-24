import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';
import 'package:url_launcher/url_launcher.dart';

import '../../domain/answer_source.dart';
import '../../kit.dart';
import '../../ui/answer_card.dart';
import '../../ui/haptics.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'look.dart';
import 'marks.dart';

typedef OpenPlace = void Function(AnswerSource source);

class AnswerPlaces extends InheritedWidget {
  const AnswerPlaces(this.open, {required super.child, this.keep, super.key});
  final OpenPlace open;
  final ValueChanged<String>? keep;

  static ValueChanged<String>? keeps(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<AnswerPlaces>()?.keep;

  static OpenPlace? of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<AnswerPlaces>()?.open;

  @override
  bool updateShouldNotify(AnswerPlaces old) => old.open != open;
}

class AnswerRoom extends InheritedWidget {
  const AnswerRoom({
    required this.top,
    required this.bottom,
    required super.child,
    super.key,
  });
  final double top, bottom;

  static AnswerRoom? of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<AnswerRoom>();

  @override
  bool updateShouldNotify(AnswerRoom old) =>
      old.top != top || old.bottom != bottom;
}

void leaveFor(AnswerSource source, OpenPlace? place) {
  final url = Uri.tryParse(source.url ?? '');
  if (source.kind != SourceKind.web) {
    place?.call(source);
  } else if (url != null && (url.isScheme('https') || url.isScheme('http'))) {
    unawaited(launchUrl(url, mode: LaunchMode.externalApplication));
  }
}

const passageOpens = Cubic(.32, .72, 0, 1);

class PassageFold extends StatefulWidget {
  const PassageFold(this.sources, {required this.place, super.key});
  final List<AnswerSource>? sources;
  final OpenPlace? place;

  @override
  State<PassageFold> createState() => _PassageFoldState();
}

class _PassageFoldState extends State<PassageFold>
    with SingleTickerProviderStateMixin {
  late final AnimationController fold;
  late List<AnswerSource>? shown = widget.sources;

  @override
  void initState() {
    super.initState();
    fold =
        AnimationController(
            vsync: this,
            duration: const Duration(milliseconds: 380),
            reverseDuration: const Duration(milliseconds: 280),
            value: widget.sources == null ? 0 : 1,
          )
          ..addStatusListener((_) => setState(() {}))
          ..addListener(_reveal);
  }

  void _reveal() {
    if (widget.sources == null) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      final room = AnswerRoom.of(context);
      final scroll = Scrollable.maybeOf(context);
      final box = context.findRenderObject();
      final view = scroll?.context.findRenderObject();
      if (room == null || box is! RenderBox || view is! RenderBox) return;
      final top = box.localToGlobal(Offset.zero, ancestor: view).dy;
      final under = top + box.size.height - (view.size.height - room.bottom);
      final spare = top - room.top - _tapped;
      final by = math.min(under, spare);
      if (by < .5) return;
      final at = scroll!.position;
      at.jumpTo(math.max(at.minScrollExtent, at.pixels - by));
    });
  }

  static const _tapped = 64.0;

  @override
  void didUpdateWidget(PassageFold old) {
    super.didUpdateWidget(old);
    final next = widget.sources;
    if (next != null) shown = next;
    if ((next == null) == (old.sources == null)) return;
    if (MediaQuery.disableAnimationsOf(context)) {
      fold.value = next == null ? 0 : 1;
    } else {
      (next == null ? fold.reverse() : fold.forward()).ignore();
    }
  }

  @override
  void dispose() {
    fold.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final sources = shown;
    if (sources == null || fold.isDismissed && widget.sources == null) {
      return const SizedBox(width: double.infinity);
    }
    final grows = CurvedAnimation(
      parent: fold,
      curve: passageOpens,
      reverseCurve: passageOpens.flipped,
    );
    return SizeTransition(
      sizeFactor: grows,
      alignment: const AlignmentDirectional(-1, -1),
      child: FadeTransition(
        opacity: CurvedAnimation(
          parent: fold,
          curve: const Interval(0, .7, curve: Curves.easeOut),
        ),
        child: Padding(
          padding: const EdgeInsets.only(top: 12, bottom: 5),
          child: PassageCard(
            sources,
            key: ValueKey(sources),
            place: widget.place,
          ),
        ),
      ),
    );
  }
}

class PassageCard extends StatefulWidget {
  const PassageCard(this.sources, {required this.place, super.key});
  final List<AnswerSource> sources;
  final OpenPlace? place;

  @override
  State<PassageCard> createState() => _PassageCardState();
}

class _PassageCardState extends State<PassageCard> {
  int at = 0;

  void _turn() {
    Haptics.select();
    setState(() => at = (at + 1) % widget.sources.length);
  }

  @override
  Widget build(BuildContext context) {
    final source = widget.sources[at];
    final web = source.kind == SourceKind.web;
    final look = AnswerType.of(context);
    final words = context.words;
    return Container(
      width: double.infinity,
      decoration: ShapeDecoration(
        color: AnswerCard.fillOf(context),
        shape: const RoundedSuperellipseBorder(
          borderRadius: BorderRadius.all(Radius.circular(UiCorner.group)),
        ),
      ),
      padding: const EdgeInsets.fromLTRB(20, 7, 12, 5),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Expanded(
                child: Padding(
                  padding: const EdgeInsets.symmetric(vertical: 11),
                  child: Text(
                    web ? source.site : words.placeOf(source),
                    style: look.label,
                  ),
                ),
              ),
              if (widget.sources.length > 1) _next(context, look),
            ],
          ),
          Padding(
            padding: const EdgeInsetsDirectional.only(end: 8),
            child: AnimatedSize(
              duration: motion(context, 300),
              curve: passageOpens,
              alignment: Alignment.topLeft,
              child: SizedBox(
                width: double.infinity,
                child: web ? _site(source, look) : _page(source, look),
              ),
            ),
          ),
          gap(4),
          if (web || widget.place != null) _leave(context, source) else gap(12),
        ],
      ),
    );
  }

  Widget _next(BuildContext context, AnswerType look) => Press(
    '${context.words.answerNext}, ${context.words.answerOf(at + 1, widget.sources.length)}',
    _turn,
    ConstrainedBox(
      constraints: const BoxConstraints(minHeight: 44, minWidth: 44),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          gap(8),
          Text(
            context.words.answerOf(at + 1, widget.sources.length),
            style: look.label,
          ),
          gap(3),
          WpGlyph(Icons.chevron_right, size: 14, color: look.quiet),
          gap(6),
        ],
      ),
    ),
    grow: false,
    radius: 10,
  );

  Widget _page(AnswerSource source, AnswerType look) {
    final tone = Tones.of(context);
    final style = type(
      18.5,
      book: true,
      height: 1.48,
      color: tone.ink,
      optical: true,
    );
    final around = style.copyWith(color: tone.secondary);
    return Text.rich(
      TextSpan(
        style: around,
        children: [
          if (source.before case final before?) TextSpan(text: '$before '),
          TextSpan(text: source.quote ?? source.label, style: style),
          if (source.after case final after?) TextSpan(text: ' $after'),
        ],
      ),
    );
  }

  Widget _site(AnswerSource source, AnswerType look) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    spacing: 3,
    children: [
      Text(source.label, style: look.small),
      if (source.quote case final quote?) Text(quote, style: look.cell),
    ],
  );

  Widget _leave(BuildContext context, AnswerSource source) {
    final web = source.kind == SourceKind.web;
    final label = web
        ? context.words.answerOpenSite(source.site)
        : context.words.answerOpenPage;
    final accent = Tones.of(context).accent;
    final open = widget.place;
    return Press(
      label,
      () => leaveFor(source, open),
      ConstrainedBox(
        constraints: const BoxConstraints(minHeight: 44),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Flexible(
              child: text(
                label,
                16,
                color: accent,
                weight: FontWeight.w500,
                tracking: -.2,
              ),
            ),
            gap(5),
            WpGlyph(
              web ? Icons.open_in_new : Icons.chevron_right,
              size: web ? 15 : 14,
              color: accent,
            ),
          ],
        ),
      ),
      grow: false,
      radius: 10,
    );
  }
}
