import 'dart:async';
import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../ui/adaptive.dart';
import '../i18n/language.dart';
import 'art.dart';
import 'director.dart';
import 'entrance.dart';
import 'frame.dart';
import 'ghost.dart';
import 'pieces.dart';

bool perchSignIn(BuildContext context) {
  final display = displayOf(context);
  return display.mobile && !display.couch;
}

class PerchPage extends StatefulWidget {
  const PerchPage(
    this.director, {
    required this.step,
    required this.title,
    required this.subtitle,
    required this.form,
    required this.foot,
    super.key,
  });
  final PerchDirector director;
  final PerchStep step;
  final String title;
  final Widget subtitle, form, foot;
  @override
  State<PerchPage> createState() => PerchPageState();
}

class PerchPageState extends State<PerchPage>
    with SingleTickerProviderStateMixin {
  static const _slide = Cubic(.2, .9, .25, 1);
  late final swap = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 500),
    value: 1,
  )..addStatusListener(_swapped);
  final art = GlobalKey(), page = GlobalKey();
  PerchStep? leaving;

  PerchDirector get director => widget.director;

  @override
  void initState() {
    super.initState();
    _arrive();
  }

  @override
  void didUpdateWidget(PerchPage oldWidget) {
    super.didUpdateWidget(oldWidget);
    _arrive();
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final still = MediaQuery.disableAnimationsOf(context);
    director.enter(still: still);
    if (director.still != still) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) director.rest(still: still);
      });
    }
  }

  @override
  void dispose() {
    swap.dispose();
    super.dispose();
  }

  void _swapped(AnimationStatus status) {
    if (status.isCompleted && leaving != null) setState(() => leaving = null);
  }

  void _arrive() {
    final before = director.step;
    if (before == widget.step) return;
    director.step = widget.step;
    if (before == null || !director.onStage) return;
    leaving = before;
    swap.value = 0;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      unawaited(swap.forward());
      unawaited(
        SemanticsService.sendAnnouncement(
          View.of(context),
          widget.title,
          Directionality.of(context),
        ),
      );
    });
  }

  void bow() {
    final scene = art.currentContext?.findRenderObject();
    final words = page.currentContext?.findRenderObject();
    if (scene is! RenderBox || words is! RenderRepaintBoundary) return;
    ui.Image? picture;
    if (!kDebugMode || !words.debugNeedsPaint) {
      picture = words.toImageSync(
        pixelRatio: MediaQuery.devicePixelRatioOf(context),
      );
    }
    director.bow(
      Farewell(
        art: scene.localToGlobal(Offset.zero) & scene.size,
        page: words.localToGlobal(Offset.zero) & words.size,
        top: MediaQuery.paddingOf(context).top,
        clock: director.clock,
        dark: perchPalette(context).dark,
        picture: picture,
      ),
    );
  }

  Widget _moving(Widget child, {required bool arriving}) => AnimatedBuilder(
    animation: swap,
    child: child,
    builder: (context, child) {
      final forward = widget.step.index > (leaving ?? widget.step).index;
      final side = forward == arriving ? 60.0 : -60.0;
      final along = _slide.transform(swap.value);
      final shown = math.min(1.0, swap.value * 500 / 280);
      return Opacity(
        opacity: arriving ? shown : 1 - shown,
        alwaysIncludeSemantics: arriving,
        child: Transform.translate(
          offset: director.still
              ? Offset.zero
              : Offset(side * (arriving ? 1 - along : along), 0),
          child: child,
        ),
      );
    },
  );

  @override
  Widget build(BuildContext context) {
    final palette = perchPalette(context), safe = MediaQuery.paddingOf(context);
    final view = MediaQuery.sizeOf(context);
    final ghost = leaving;
    final form = Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          header: true,
          label: widget.title,
          child: ConstrainedBox(
            constraints: const BoxConstraints(minHeight: 42),
            child: PerchName(director, palette),
          ),
        ),
        PerchEntrance(
          director,
          from: 2.25,
          until: 2.8,
          rise: 8,
          child: ConstrainedBox(
            constraints: const BoxConstraints(minHeight: 54),
            child: Align(
              alignment: Alignment.topCenter,
              child: Padding(
                padding: const EdgeInsets.only(bottom: 10),
                child: widget.subtitle,
              ),
            ),
          ),
        ),
        PerchEntrance(
          director,
          from: 1.35,
          until: 2.05,
          rise: 26,
          shakes: true,
          child: AnimatedBuilder(
            animation: swap,
            builder: (context, _) => PerchSwap(
              progress: _slide.transform(swap.value),
              arriving: _moving(widget.form, arriving: true),
              leaving: ghost == null
                  ? null
                  : ExcludeSemantics(
                      child: ExcludeFocus(
                        child: IgnorePointer(
                          child: _moving(
                            PerchGhost(ghost, director),
                            arriving: false,
                          ),
                        ),
                      ),
                    ),
            ),
          ),
        ),
      ],
    );
    return AnnotatedRegion<SystemUiOverlayStyle>(
      value: palette.dark
          ? SystemUiOverlayStyle.light
          : SystemUiOverlayStyle.dark,
      child: Stack(
        clipBehavior: Clip.none,
        fit: StackFit.expand,
        children: [
          Positioned(
            left: 0,
            top: 0,
            width: view.width,
            height: view.height,
            child: ColoredBox(color: palette.ground),
          ),
          LayoutBuilder(
            builder: (context, room) => SingleChildScrollView(
              keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
              child: PerchFrame(
                view: view,
                safe: safe,
                keyboard: math.max(0, view.height - room.maxHeight),
                art: PerchArt(
                  director,
                  key: art,
                  dark: palette.dark,
                  label: context.words.perchPicture,
                  top: safe.top,
                ),
                form: RepaintBoundary(key: page, child: form),
                foot: PerchEntrance(
                  director,
                  from: 1.7,
                  until: 2.4,
                  child: widget.foot,
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }
}
