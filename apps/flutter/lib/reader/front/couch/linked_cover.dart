import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../data/location.dart';
import '../../../domain/cover_title.dart';
import '../../../ui/couch/glow.dart';
import '../../../ui/couch/standing.dart';
import '../../artwork.dart';
import '../../library_session.dart';

class LinkedCover extends StatefulWidget {
  const LinkedCover(
    this.session,
    this.book, {
    required this.corner,
    required this.child,
    this.up,
    super.key,
  }) : opened = false;

  const LinkedCover.opened(
    this.session,
    this.book, {
    required this.corner,
    required this.child,
    super.key,
  }) : opened = true,
       up = null;

  final LibrarySession session;
  final CoverRef book;
  final double corner;
  final bool opened;
  final bool? up;
  final Widget child;

  @override
  State<LinkedCover> createState() => _LinkedCoverState();
}

class LinkedPage extends MaterialPageRoute<void> {
  LinkedPage({required super.builder, super.settings});

  @override
  bool get allowSnapshotting => switch (animation?.value) {
    null || 0 || 1 => false,
    _ => true,
  };
}

Future<void> showLinkedPage(
  BuildContext context,
  Widget page, {
  ReaderLocation? location,
}) => Navigator.of(context).push(
  LinkedPage(
    settings: RouteSettings(arguments: location),
    builder: (_) => page,
  ),
);

class _LeftFrom {
  static final _pages = Expando<_LeftFrom>();
  static _LeftFrom of(Object page) => _pages[page] ??= _LeftFrom();
  _LinkedCoverState? cover;
}

class _LinkedCoverState extends State<LinkedCover> {
  _LeftFrom? _page;
  bool _up = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _mark();
  }

  @override
  void didUpdateWidget(LinkedCover old) {
    super.didUpdateWidget(old);
    _mark();
  }

  void _mark() {
    final route = ModalRoute.of(context);
    _page = route == null ? null : _LeftFrom.of(route);
    if (widget.opened) return;
    final was = _up;
    _up = widget.up ?? Standing.of(context);
    if (_up) {
      _page?.cover = this;
    } else if (was && (route?.isCurrent ?? false)) {
      _forget();
    }
  }

  void _forget() {
    if (_page?.cover == this) _page?.cover = null;
  }

  @override
  void dispose() {
    _forget();
    super.dispose();
  }

  bool get _travels {
    final left = _page?.cover;
    if (!widget.opened) return left == this;
    return left?.widget.book.id != widget.book.id && _seen;
  }

  bool get _seen {
    if ((CouchStage.filmOf(context)?.value ?? 0) > .5) return false;
    final box = context.findRenderObject();
    return box is RenderBox &&
        box.hasSize &&
        box.localToGlobal(box.size.center(Offset.zero)).dy > 0;
  }

  @override
  Widget build(BuildContext context) {
    if (MediaQuery.disableAnimationsOf(context)) return widget.child;
    return _Travels(
      this,
      child: Hero(
        key: ValueKey(widget.book.id),
        tag: ('couch', widget.book.id),
        createRectTween: (begin, end) => RectTween(begin: begin, end: end),
        flightShuttleBuilder: _flying,
        child: widget.child,
      ),
    );
  }

  Widget _flying(
    BuildContext context,
    Animation<double> animation,
    HeroFlightDirection way,
    BuildContext from,
    BuildContext to,
  ) {
    final push = way == HeroFlightDirection.push;
    final small = _cornerOf(push ? from : to);
    final large = _cornerOf(push ? to : from);
    return AnimatedBuilder(
      animation: animation,
      builder: (_, picture) => ClipRRect(
        key: const Key('flying cover'),
        borderRadius: BorderRadius.circular(
          small + (large - small) * animation.value,
        ),
        child: picture,
      ),
      child: _Picture(widget.session, widget.book),
    );
  }

  double _cornerOf(BuildContext hero) =>
      hero.findAncestorWidgetOfExactType<LinkedCover>()?.corner ??
      widget.corner;
}

class _Travels extends HeroMode {
  const _Travels(this.cover, {required super.child});
  final _LinkedCoverState cover;

  @override
  bool get enabled => cover._travels;
}

class _Picture extends StatelessWidget {
  const _Picture(this.session, this.book);
  final LibrarySession session;
  final CoverRef book;

  static const _size = Size(480, 720);

  @override
  Widget build(BuildContext context) {
    final plain = FittedBox(
      fit: BoxFit.fill,
      child: SizedBox.fromSize(
        size: _size,
        child: PlainCover(
          coverTitle(book.title),
          _size.width,
          author: book.author,
        ),
      ),
    );
    return book.drawn
        ? plain
        : CoverImage(
            session,
            book.id,
            width: _size.width,
            height: _size.height,
            fit: BoxFit.fill,
            fallback: plain,
          );
  }
}
