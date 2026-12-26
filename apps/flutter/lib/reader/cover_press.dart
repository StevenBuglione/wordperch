import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../domain/wire_values.dart';
import '../kit.dart';
import '../ui/couch/standing.dart';
import '../ui/cover_lift.dart';
import '../ui/cover_menu.dart';
import '../ui/glass_menu.dart';
import '../ui/menu_look.dart';
import 'book_actions.dart';
import 'components.dart';
import 'front/couch/hold_menu.dart';
import 'i18n/language.dart';
import 'library_session.dart';

class CoverPress extends StatefulWidget {
  const CoverPress(
    this.session,
    this.book,
    this.name,
    this.open,
    this.child, {
    this.radius = 10,
    this.grow = true,
    this.lifts = true,
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final String name;
  final VoidCallback open;
  final Widget child;
  final bool grow, lifts;
  final double radius;

  @override
  State<CoverPress> createState() => _CoverPressState();
}

class _CoverPressState extends State<CoverPress> with TickerProviderStateMixin {
  late final CoverHold _hold;
  Future<Json>? _asked;

  @override
  void initState() {
    super.initState();
    _hold = CoverHold(this)..sharp.addListener(_ask);
  }

  void _ask() {
    if (!_hold.sharp.value) {
      _asked = null;
      return;
    }
    if (!displayOf(context).mobile || widget.session.offline) return;
    _asked ??= widget.session.browse.marks(widget.book.id)..ignore();
  }

  @override
  void dispose() {
    _hold.dispose();
    super.dispose();
  }

  String get _said => widget.book.recorded
      ? '${widget.name}, ${context.words.libraryAudiobook}'
      : widget.name;

  Widget _actions(BuildContext _) => BookActions(
    widget.session,
    widget.book,
    compact: true,
    preview: true,
    asked: _asked,
  );

  Future<void> _preview() async {
    final close = context.words.commonClose;
    final width = MenuLook.widthOf(context);
    final chosen = widget.lifts
        ? await showCoverMenu<Object>(
            context,
            _hold,
            dismiss: close,
            width: width,
            builder: _actions,
          )
        : await showGlassPopover<Object>(
            context,
            dismiss: close,
            origin: AlignmentDirectional.topCenter,
            width: width,
            builder: _actions,
          );
    if (!mounted) return;
    final outcome = await followBookMenu(context, chosen);
    if (!mounted || outcome != BookMenuResult.about) return;
    _hold.giveBack();
    widget.open();
  }

  @override
  Widget build(BuildContext context) {
    final couch = displayOf(context).couch;
    final holds =
        (displayOf(context).mobile || couch) && !widget.session.offline;
    final lifts = holds && widget.lifts && !couch;
    final still = MediaQuery.disableAnimationsOf(context);
    return Listener(
      onPointerDown: lifts ? (touch) => _hold.press(touch, still: still) : null,
      onPointerMove: lifts ? _hold.move : null,
      onPointerUp: lifts ? _hold.letGo : null,
      onPointerCancel: lifts ? _hold.letGo : null,
      child: CoverHoldScope(
        lifts ? _hold : null,
        child: Press(
          _said,
          widget.open,
          widget.child,
          radius: widget.radius,
          grow: widget.grow,
          pointerFeedback: !lifts,
          holdAfter: lifts ? LiftLook.wait : null,
          look: couch && widget.lifts ? FocusLook.own : FocusLook.fill,
          onLongPress: !holds
              ? null
              : couch
              ? () => showHoldMenu(
                  context,
                  widget.session,
                  widget.book,
                  (_) => widget.open(),
                )
              : _preview,
        ),
      ),
    );
  }
}
