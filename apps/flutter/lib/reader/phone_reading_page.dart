import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/clear_top.dart';
import '../ui/ground.dart';
import '../ui/phone_clock.dart';
import 'components.dart';
import 'display_options.dart';
import 'dock_scroll.dart';
import 'page_heading.dart';
import 'page_room.dart';
import 'reading_session.dart';

class PhoneReadingPage extends StatefulWidget {
  const PhoneReadingPage({
    required this.r,
    required this.shown,
    required this.child,
    this.reveal,
    this.hide,
    super.key,
  });
  final ReadingSession r;
  final bool shown;
  final VoidCallback? reveal, hide;
  final Widget child;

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
  final _scroll = GlobalKey<DockScrollState>();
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
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => MediaQuery(
    data: _steady(MediaQuery.of(context)),
    child: Builder(builder: _page),
  );

  Widget _page(BuildContext context) {
    final r = widget.r, flowing = !r.look.paged;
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
          : _bounded(context),
    );
    return Grounded(
      PlainGround.of(PageTone.of(r).palette(context).background),
      child: DockScroll(
        key: _scroll,
        child: Builder(
          builder: (context) =>
              flowing ? DockScroll.of(context).observe(context, page) : page,
        ),
      ),
    );
  }

  Widget _bounded(BuildContext context) {
    final safe = MediaQuery.paddingOf(context);
    return Padding(
      padding: EdgeInsets.only(
        top: safe.top + pageHeadingHeight(context),
        bottom:
            safe.bottom +
            pageBottomInset(context, paged: true, safeBottom: safe.bottom),
      ),
      child: widget.child,
    );
  }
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
