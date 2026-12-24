import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/rendering.dart';
import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/clear_top.dart';
import '../ui/ground.dart';
import '../ui/phone_clock.dart';
import 'components.dart';
import 'display_options.dart';
import 'dock_scroll.dart';
import 'focus/progress.dart';
import 'i18n/language.dart';
import 'live/clear.dart';
import 'page_heading.dart';
import 'page_icons.dart';
import 'page_room.dart';
import 'page_timeline.dart';
import 'page_tone.dart';
import 'reading_session.dart';

class PhoneReadingPage extends StatefulWidget {
  const PhoneReadingPage({
    required this.r,
    required this.title,
    required this.shown,
    required this.back,
    required this.bookmark,
    required this.more,
    required this.dock,
    required this.child,
    this.reveal,
    this.hide,
    super.key,
  });
  final ReadingSession r;
  final String title;
  final bool shown;
  final VoidCallback back;
  final VoidCallback? reveal, hide;
  final Widget bookmark, child;
  final ValueChanged<BuildContext> more;
  final Widget Function(Widget progress, {required bool resting}) dock;

  @override
  State<PhoneReadingPage> createState() => _PhoneReadingPageState();
}

class _PhoneReadingPageState extends State<PhoneReadingPage>
    with SingleTickerProviderStateMixin {
  late final _motion = AnimationController(
    vsync: this,
    duration: const Duration(milliseconds: 200),
    value: widget.shown ? 1 : 0,
  );
  late final _level = CurvedAnimation(
    parent: _motion,
    curve: Curves.easeOutCubic,
    reverseCurve: Curves.easeInCubic,
  );
  static const _oneMore = 44.0 + 8;
  final _scroll = GlobalKey<DockScrollState>();
  final _bars = FocusNode(
    debugLabel: 'reading bars',
    canRequestFocus: false,
    skipTraversal: true,
  );
  late final _clock = PhoneClock(() => widget.reveal?.call());
  bool _shown = true;
  Size? _size;
  double _top = 0;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      _scroll.currentState?.compact.addListener(_follow);
      if (!widget.shown) widget.reveal?.call();
    });
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _settle();
  }

  @override
  void didUpdateWidget(PhoneReadingPage old) {
    super.didUpdateWidget(old);
    _settle();
  }

  void _follow() => _scroll.currentState!.compact.value
      ? widget.hide?.call()
      : widget.reveal?.call();

  void _settle() {
    _shown = widget.shown || MediaQuery.accessibleNavigationOf(context);
    _scroll.currentState?.compact.value = !widget.shown;
    if (!_shown && _bars.hasFocus) _bars.unfocus();
    if (MediaQuery.disableAnimationsOf(context)) {
      _motion.value = _shown ? 1 : 0;
    } else {
      unawaited(_shown ? _motion.forward() : _motion.reverse());
    }
    if (widget.hide == null) return;
    _clock.hide(!_shown && ModalRoute.of(context)?.isCurrent != false);
  }

  MediaQueryData _steady(MediaQueryData screen) {
    if (_size != screen.size) {
      _size = screen.size;
      _top = 0;
    }
    _top = math.max(_top, screen.padding.top);
    return screen.copyWith(
      padding: screen.padding.copyWith(top: _top),
      viewPadding: screen.viewPadding.copyWith(
        top: math.max(_top, screen.viewPadding.top),
      ),
    );
  }

  @override
  void dispose() {
    _clock.dispose();
    _level.dispose();
    _motion.dispose();
    _bars.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => MediaQuery(
    data: _steady(MediaQuery.of(context)),
    child: Builder(builder: _page),
  );

  Widget _page(BuildContext context) {
    final r = widget.r, flowing = !r.look.paged;
    final safe = MediaQuery.paddingOf(context);
    final tones = pageControlsTone(
      context,
      PageTone.of(r).palette(context).background,
    );
    final page = GestureDetector(
      excludeFromSemantics: true,
      behavior: HitTestBehavior.opaque,
      onTapUp: (tap) {
        final x = tap.globalPosition.dx / displayOf(context).w;
        if (widget.shown) {
          widget.hide?.call();
        } else if (!flowing && (x < .22 || x > .78)) {
          r.turnPage?.call(x > .78);
        } else {
          widget.reveal?.call();
        }
      },
      child: flowing
          ? TopBarShown(
              PhoneClock.canHide ? _level : kAlwaysCompleteAnimation,
              child: PageRoom.behindBars(context, child: widget.child),
            )
          : Padding(
              padding: EdgeInsets.only(
                top: safe.top + pageHeadingHeight(context),
                bottom:
                    safe.bottom +
                    pageBottomInset(
                      context,
                      paged: true,
                      safeBottom: safe.bottom,
                    ),
              ),
              child: widget.child,
            ),
    );
    return Grounded(
      PlainGround.of(PageTone.of(r).palette(context).background),
      child: Stack(
        fit: StackFit.expand,
        children: [
          DockScroll(
            key: _scroll,
            child: Builder(
              builder: (context) => flowing
                  ? DockScroll.of(context).observe(context, page)
                  : page,
            ),
          ),
          if (showPageProgress(context))
            IgnorePointer(
              child: FadeTransition(
                opacity: ReverseAnimation(_level),
                child: ToneScope(tones, child: _FloatingProgress(r)),
              ),
            ),
          _Reach(
            open: _shown,
            child: Focus(
              focusNode: _bars,
              onFocusChange: (inside) {
                if (inside && !_shown) widget.reveal?.call();
              },
              child: FadeTransition(
                opacity: _level,
                alwaysIncludeSemantics: true,
                child: ToneScope(
                  tones,
                  child: SafeArea(
                    child: Stack(
                      fit: StackFit.expand,
                      children: [
                        Align(
                          alignment: Alignment.topCenter,
                          child: _Slide(_level, -14, _header(context)),
                        ),
                        Align(
                          alignment: Alignment.bottomCenter,
                          child: KeepClear(
                            child: _Slide(
                              _level,
                              14,
                              _dock(context, safe.bottom),
                            ),
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }

  Widget _header(BuildContext context) {
    final words = context.words, ink = pageInk(widget.r);
    return Padding(
      padding: EdgeInsets.symmetric(
        horizontal: 12,
        vertical: (pageHeadingHeight(context) - 44) / 2,
      ),
      child: SizedBox(
        height: 44,
        child: GlassGroup(
          child: NavigationToolbar(
            middleSpacing: 10,
            leading: GlassSurface(
              child: pageButton(
                words.clientCloseBook,
                PageIcon.chevronLeft,
                widget.back,
                tint: ink,
              ),
            ),
            middle: LayoutBuilder(
              builder: (context, room) => ConstrainedBox(
                constraints: BoxConstraints(
                  maxWidth: math.max(0, room.maxWidth - _oneMore),
                ),
                child: PageTitle(widget.title),
              ),
            ),
            trailing: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                GlassSurface(child: widget.bookmark),
                gap(8),
                Builder(
                  builder: (anchor) => GlassSurface(
                    child: pageButton(
                      words.readerChromeMore,
                      PageIcon.ellipsis,
                      () => widget.more(anchor),
                      tint: ink,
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

  Widget _dock(BuildContext context, double safeBottom) {
    final r = widget.r, margin = displayOf(context).w < 380 ? 12.0 : 24.0;
    return Padding(
      padding: EdgeInsets.fromLTRB(margin, 0, margin, dockMargin(safeBottom)),
      child: GestureDetector(
        onVerticalDragEnd: (drag) {
          if ((drag.primaryVelocity ?? 0) > 125) widget.hide?.call();
        },
        child: ProgressControls(
          r,
          (toggle, hideInfo) => widget.dock(
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 12),
              child: PageTimeline(
                r,
                foreground: pageInk(r),
                showLabel: showPageProgress(context),
                docked: true,
                toggleInfo: toggle,
                hideInfo: hideInfo,
              ),
            ),
            resting: !_shown,
          ),
        ),
      ),
    );
  }
}

class _Slide extends StatelessWidget {
  const _Slide(this.level, this.away, this.child);
  final Animation<double> level;
  final double away;
  final Widget child;

  @override
  Widget build(BuildContext context) => AnimatedBuilder(
    animation: level,
    child: child,
    builder: (context, child) => Transform.translate(
      offset: Offset(0, away * (1 - level.value)),
      child: child,
    ),
  );
}

class _Reach extends SingleChildRenderObjectWidget {
  const _Reach({required this.open, super.child});
  final bool open;

  @override
  RenderObject createRenderObject(BuildContext context) => _RenderReach(open);

  @override
  void updateRenderObject(BuildContext context, _RenderReach render) =>
      render.open = open;
}

class _RenderReach extends RenderProxyBox {
  _RenderReach(this.open);
  bool open;

  @override
  bool hitTest(BoxHitTestResult result, {required Offset position}) =>
      open && super.hitTest(result, position: position);
}

class _FloatingProgress extends StatelessWidget {
  const _FloatingProgress(this.r);
  final ReadingSession r;

  @override
  Widget build(BuildContext context) => SafeArea(
    child: Align(
      alignment: Alignment.bottomCenter,
      child: Padding(
        padding: EdgeInsets.fromLTRB(
          24,
          0,
          24,
          dockMargin(MediaQuery.paddingOf(context).bottom),
        ),
        child: GlassSurface(
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 13, vertical: 6),
            child: text(
              pageProgressLabel(context, r),
              13,
              weight: FontWeight.w500,
              lines: 1,
            ),
          ),
        ),
      ),
    ),
  );
}

class PageTitle extends StatelessWidget {
  const PageTitle(this.title, {super.key});
  final String title;
  @override
  Widget build(BuildContext context) => GlassSurface(
    child: ConstrainedBox(
      constraints: const BoxConstraints(minHeight: 44),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 16),
        child: Center(
          widthFactor: 1,
          heightFactor: 1,
          child: MediaQuery.withClampedTextScaling(
            maxScaleFactor: 1.35,
            child: text(title, 16, lines: 1, bold: true, phone: PhoneText.body),
          ),
        ),
      ),
    ),
  );
}
