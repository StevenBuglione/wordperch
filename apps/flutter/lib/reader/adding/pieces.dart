import 'dart:async';

import 'package:flutter/rendering.dart';
import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../domain/arrival.dart';
import '../../kit.dart';
import '../../ui/hint_ink.dart';
import '../../ui/reader_sheet.dart';
import '../../ui/shimmer.dart';
import '../../ui/whole_label.dart';
import '../../ui/wp_glyph.dart';
import '../front/parts.dart';
import '../front/seated_cover.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'words.dart';

double withText(BuildContext context, double size, {double most = 2}) =>
    size * (MediaQuery.textScalerOf(context).scale(17) / 17).clamp(1, most);

class Pill extends StatelessWidget {
  const Pill(this.label, this.run, {this.strong = false, super.key});
  final String label;
  final VoidCallback run;
  final bool strong;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final face = tones.isDark ? Colors.black : tones.canvas;
    return Press(
      label,
      run,
      Container(
        constraints: const BoxConstraints(minHeight: 36),
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 7),
        decoration: BoxDecoration(
          color: strong ? tones.ink : tones.ink.withValues(alpha: .13),
          borderRadius: BorderRadius.circular(36),
        ),
        child: Text(
          label,
          style: type(
            PhoneText.second.size,
            weight: FontWeight.w600,
            tracking: -.2,
            color: strong ? face : tones.ink,
            optical: true,
          ),
        ),
      ),
      grow: false,
    );
  }
}

class SheetProblem extends StatelessWidget {
  const SheetProblem(this.said, {this.centred = false, super.key});
  final String said;
  final bool centred;

  @override
  Widget build(BuildContext context) => Semantics(
    liveRegion: true,
    child: text(
      said,
      PhoneText.second.size,
      tracking: -.2,
      color: Tones.of(context).danger,
      align: centred ? TextAlign.center : null,
    ),
  );
}

class PillRow extends StatelessWidget {
  const PillRow(this.children, {super.key});
  final List<Widget> children;

  @override
  Widget build(BuildContext context) =>
      Wrap(spacing: 8, runSpacing: 8, children: children);
}

class OnlyYou extends StatelessWidget {
  const OnlyYou({super.key});

  @override
  Widget build(BuildContext context) => Row(
    mainAxisSize: MainAxisSize.min,
    spacing: 4,
    children: [
      WpGlyph(
        Icons.lock_outline,
        size: withText(context, 14),
        color: quietOnTint(context),
      ),
      Flexible(
        child: text(
          context.words.addingOnlyYou,
          PhoneText.second.size,
          color: quietOnTint(context),
          tracking: -.2,
        ),
      ),
    ],
  );
}

class SentLine extends StatelessWidget {
  const SentLine(this.part, {this.still = false, super.key});
  final double part;
  final bool still;

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    return ClipRRect(
      borderRadius: BorderRadius.circular(4),
      child: TweenAnimationBuilder(
        tween: Tween(end: part),
        duration: motion(context, 400),
        builder: (context, shown, _) => LinearProgressIndicator(
          value: shown,
          minHeight: 4,
          backgroundColor: ink.withValues(alpha: .14),
          color: ink.withValues(alpha: still ? .4 : .86),
        ),
      ),
    );
  }
}

class ArrivingCover extends StatefulWidget {
  const ArrivingCover(this.session, this.arrival, this.height, {super.key});
  final LibrarySession session;
  final Arrival arrival;
  final double height;

  @override
  State<ArrivingCover> createState() => _ArrivingCoverState();
}

class _ArrivingCoverState extends State<ArrivingCover>
    with SingleTickerProviderStateMixin {
  late final reveal = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 640),
    value: 1,
  );

  @override
  void didUpdateWidget(ArrivingCover old) {
    super.didUpdateWidget(old);
    if (old.arrival.book != null || widget.arrival.book == null) return;
    if (MediaQuery.disableAnimationsOf(context)) return;
    unawaited(reveal.forward(from: 0));
  }

  @override
  void dispose() {
    reveal.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final height = widget.height, width = height * 2 / 3;
    final book = widget.arrival.book;
    if (book == null) return _Blank(height, widget.arrival.stage);
    return Stack(
      children: [
        SeatedCover(widget.session, coverOf(book), height, widest: width),
        Positioned.fill(
          child: IgnorePointer(
            child: FadeTransition(
              opacity: ReverseAnimation(reveal),
              child: ClipRRect(
                borderRadius: BorderRadius.circular(3),
                child: ColoredBox(color: Tones.of(context).raised),
              ),
            ),
          ),
        ),
      ],
    );
  }
}

class _Blank extends StatelessWidget {
  const _Blank(this.height, this.stage);
  final double height;
  final ArrivalStage stage;

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    final cover = Container(
      width: height * 2 / 3,
      height: height,
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(4),
        color: ink.withValues(alpha: .1),
        border: Border.all(color: ink.withValues(alpha: .2), width: .8),
      ),
      alignment: Alignment.center,
      child: stage == ArrivalStage.failed
          ? WpGlyph(
              Icons.article_outlined,
              size: height * .3,
              color: ink.withValues(alpha: .5),
            )
          : null,
    );
    return switch (stage) {
      ArrivalStage.sending || ArrivalStage.checking => Shimmer(cover),
      _ => cover,
    };
  }
}

CoverRef choiceCover(BookChoice choice, QuestionAbout about) => CoverRef(
  id: choice.cover ?? choice.id,
  title: choice.name,
  author: switch (about) {
    QuestionAbout.book || QuestionAbout.record => choice.author,
    _ => null,
  },
  drawn: choice.cover == null,
);

class Field extends StatelessWidget {
  const Field(
    this.words, {
    this.hint,
    this.icon,
    this.lines = 1,
    this.keyboard,
    this.changed,
    this.search,
    this.ready = false,
    super.key,
  });
  final bool ready;
  final TextEditingController words;
  final String? hint;
  final IconData? icon;
  final int lines;
  final TextInputType? keyboard;
  final ValueChanged<String>? changed;
  final VoidCallback? search;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final look = type(
      PhoneText.body.size,
      color: hintInk(context),
      tracking: -.35,
    );
    final (plain, whole) = WholeLabel.of(context, hint ?? '', look);
    return TextField(
      controller: words,
      autofocus: ready,
      minLines: 1,
      maxLines: lines,
      keyboardType: keyboard,
      onChanged: changed,
      textInputAction: search == null ? null : TextInputAction.search,
      onSubmitted: search == null ? null : (_) => search!(),
      cursorColor: GlassSurface.selection(context),
      style: type(
        PhoneText.body.size,
        color: tones.ink,
        tracking: -.35,
        optical: true,
      ),
      decoration: InputDecoration(
        filled: true,
        fillColor: tabFill(tones),
        hintText: plain,
        hint: whole,
        hintStyle: look,
        prefixIcon: switch (icon) {
          final mark? => Center(
            widthFactor: 1,
            heightFactor: 1,
            child: Padding(
              padding: const EdgeInsetsDirectional.only(start: 14, end: 9),
              child: WpGlyph(mark, size: 19, color: quiet(context)),
            ),
          ),
          null => null,
        },
        prefixIconConstraints: const BoxConstraints(),
        contentPadding: const EdgeInsets.symmetric(
          horizontal: 16,
          vertical: 15,
        ),
        border: OutlineInputBorder(
          borderRadius: BorderRadius.circular(16),
          borderSide: BorderSide.none,
        ),
      ),
    );
  }
}

Future<T?> smallSheet<T>(BuildContext context, Widget child) =>
    showReaderSheet<T>(
      context: context,
      rounded: true,
      backgroundColor: Tones.of(context).raised,
      constraints: BoxConstraints(
        maxWidth: UiSize.sheet,
        maxHeight: MediaQuery.sizeOf(context).height * .88,
      ),
      builder: (context) => Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          const SheetGrip(),
          Flexible(
            child: SingleChildScrollView(
              padding: EdgeInsets.fromLTRB(
                UiEdge.page,
                16,
                UiEdge.page,
                20 +
                    MediaQuery.viewPaddingOf(context).bottom +
                    MediaQuery.viewInsetsOf(context).bottom,
              ),
              child: SizedBox(width: double.infinity, child: child),
            ),
          ),
        ],
      ),
    );

class WayToTop {
  WayToTop._(this._position, this._top, this._time);
  final ScrollPosition _position;
  final double _top;
  final Duration _time;

  static WayToTop? of(BuildContext context) {
    final position = Scrollable.maybeOf(context)?.position;
    final box = context.findRenderObject();
    if (position == null || box == null || !position.hasPixels) return null;
    final view = RenderAbstractViewport.maybeOf(box);
    if (view == null) return null;
    final bars = MediaQuery.viewPaddingOf(context).top + 100;
    return WayToTop._(
      position,
      view.getOffsetToReveal(box, 0).offset - bars,
      motion(context, 320),
    );
  }

  void go() => WidgetsBinding.instance.addPostFrameCallback((_) {
    if (!_position.hasPixels || !_position.context.storageContext.mounted) {
      return;
    }
    final to = _top.clamp(_position.minScrollExtent, _position.maxScrollExtent);
    if (_position.pixels <= to) return;
    if (_time == Duration.zero) return _position.jumpTo(to);
    unawaited(
      _position.animateTo(to, duration: _time, curve: Curves.easeOutCubic),
    );
  });
}
