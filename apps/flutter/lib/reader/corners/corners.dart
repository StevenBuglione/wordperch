import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/reading_settings.dart';
import '../../kit.dart';
import '../../ui/faded_glass.dart';
import '../../ui/symbol_view.dart';
import '../chat/phone_passage.dart';
import '../i18n/language.dart';
import '../live/clear.dart';
import '../place_store.dart';
import '../reading_session.dart';
import 'icons.dart';
import 'place_pill.dart';
import 'reach.dart';
import 'room.dart';
import 'view_button.dart';

class ReadingCorners extends StatefulWidget {
  const ReadingCorners(
    this.r, {
    required this.way,
    required this.shown,
    required this.close,
    required this.choose,
    required this.more,
    required this.openPlaces,
    this.places,
    this.mark,
    this.reveal,
    this.top,
    this.covered = false,
    this.bottom,
    this.edge,
    this.tall = false,
    this.strength = 1,
    super.key,
  });
  final ReadingSession r;
  final ReadingWay way;
  final bool shown, tall;
  final double strength;
  final VoidCallback close, openPlaces;
  final VoidCallback? mark, reveal;
  final ValueChanged<ReadingWay> choose;
  final Future<void> Function(BuildContext anchor) more;
  final Places? places;
  final Widget? top, bottom, edge;
  final bool covered;

  @override
  State<ReadingCorners> createState() => _ReadingCornersState();
}

class _ReadingCornersState extends State<ReadingCorners>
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
  final _views = GlobalKey<ViewButtonState>();
  bool _menuOpen = false, _pillOpen = false;

  Future<void> _more(BuildContext anchor) async {
    if (_menuOpen) return;
    setState(() => _menuOpen = true);
    try {
      await widget.more(anchor);
    } finally {
      if (mounted) setState(() => _menuOpen = false);
    }
  }

  @override
  void didUpdateWidget(ReadingCorners oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.shown == widget.shown) return;
    if (!widget.shown) _views.currentState?.close();
    if (MediaQuery.disableAnimationsOf(context)) {
      _motion.duration = crossfade;
    }
    unawaited(widget.shown ? _motion.forward() : _motion.reverse());
  }

  @override
  void dispose() {
    widget.r.openOver.forget(this);
    _level.dispose();
    _motion.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Reach(
    holds: (_) => widget.shown,
    child: ExcludeFocus(
      excluding: !widget.shown && widget.reveal == null,
      child: Focus(
        canRequestFocus: false,
        skipTraversal: true,
        onFocusChange: (inside) {
          if (inside && !widget.shown) widget.reveal?.call();
        },
        child: FadedGlass.over(
          _level,
          heardWhenGone: widget.reveal != null,
          FadedGlass(
            widget.strength,
            child: GlassGroup(child: _corners(context)),
          ),
        ),
      ),
    ),
  );

  Widget _corners(BuildContext context) {
    final room = CornerRoom.of(context);
    final words = context.words;
    return NotificationListener<PillOpened>(
      onNotification: (pill) {
        setState(() => _pillOpen = pill.open);
        return true;
      },
      child: Stack(
        fit: StackFit.expand,
        children: [
          if (widget.edge case final edge?) Positioned.fill(child: edge),
          switch (PhoneQuestionSlot.of(context)) {
            final question? => _middle(room, room.topMiddle, question),
            null => _middle(
              room,
              widget.tall ? room.close.center.dy : room.topMiddle,
              widget.top,
              away: widget.covered,
              width: room.topWidth,
            ),
          },
          _middle(room, room.bottomMiddle, widget.bottom, away: _menuOpen),
          _corner(
            room.close,
            Press(
              words.clientCloseBook,
              widget.close,
              const CornerSymbol(WpSymbol.close),
              feel: true,
            ),
            away: _pillOpen,
          ),
          _corner(room.bookmark, _bookmark(words), away: _pillOpen),
          _corner(
            room.more,
            Builder(
              builder: (anchor) => Press(
                words.readerChromeMore,
                () => unawaited(_more(anchor)),
                onLongPress: () => unawaited(_more(anchor)),
                const CornerSymbol(WpSymbol.more),
              ),
            ),
          ),
          Positioned.fromRect(
            rect: room.view,
            child: const IgnorePointer(
              child: KeepClear(child: SizedBox.expand()),
            ),
          ),
          ViewButton(
            key: _views,
            way: widget.way,
            home: room.view.center,
            choose: widget.choose,
            opened: ({required open, required close}) {
              if (open && !widget.shown) widget.reveal?.call();
              widget.r.openOver.show(this, open: open, close: close);
            },
          ),
        ],
      ),
    );
  }

  Widget _bookmark(ReaderStrings words) => ListenableBuilder(
    listenable: widget.places ?? const AlwaysStoppedAnimation(0),
    builder: (context, _) {
      final set = widget.places?.here(widget.r) != null;
      return Press(
        set ? words.readerRemoveBookmark : words.clientAddBookmark,
        widget.mark ?? () {},
        onLongPress: widget.openPlaces,
        CornerBookmark(set: set),
      );
    },
  );

  Widget _corner(Rect place, Widget child, {bool away = false}) =>
      Positioned.fromRect(
        rect: place,
        child: _aside(away, KeepClear(child: GlassSurface(child: child))),
      );

  static const _unseen = .003;

  Widget _aside(bool away, Widget child) => IgnorePointer(
    ignoring: away,
    child: ExcludeSemantics(
      excluding: away,
      child: FadedGlass.towards(
        away ? _unseen : 1,
        duration: motion(context, 160),
        child: child,
      ),
    ),
  );

  Widget _middle(
    CornerRoom room,
    double middle,
    Widget? child, {
    bool away = false,
    double? width,
  }) => Positioned(
    left: (room.screen.width - (width ?? room.middleWidth)) / 2,
    width: width ?? room.middleWidth,
    top: middle - 40,
    height: 80,
    child: _aside(
      away,
      Center(child: child == null ? null : KeepClear(child: child)),
    ),
  );
}
