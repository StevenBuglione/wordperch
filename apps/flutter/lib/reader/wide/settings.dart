import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../domain/settings_map.dart';
import '../../kit.dart';
import '../../ui/clear_top.dart';
import '../../ui/ground.dart';
import '../../ui/top_middle.dart';
import '../../ui/top_row.dart';
import '../i18n/language.dart';
import '../navigation.dart';
import '../page_top.dart';
import '../phone_chrome.dart';
import '../settings/pane.dart';
import '../settings/route.dart';
import 'room.dart';
import 'steps.dart';
import 'tabs.dart';

typedef SettingsStart = ({
  SettingsRow row,
  Widget? page,
  Widget? above,
  ReaderLocation? place,
});

typedef SettingsChoice = Future<void> Function(SettingsRow row);

class WideSettings extends StatefulWidget {
  const WideSettings({
    required this.list,
    required this.page,
    required this.place,
    this.start,
    super.key,
  });
  final Widget Function(SettingsRow? chosen, SettingsChoice choose) list;
  final Widget Function(SettingsRow row) page;
  final ReaderLocation Function(SettingsRow row) place;
  final SettingsStart? start;

  static ({double start, double width}) seat(double width, double letters) {
    final room = _Room(width, letters);
    return (start: room.start + room.list + room.gap, width: room.pane);
  }

  @override
  State<WideSettings> createState() => _WideSettingsState();
}

class _WideSettingsState extends State<WideSettings> {
  static const _first = SettingsRow.account;
  final _pages = GlobalKey<NavigatorState>();
  late final _steps = PageSteps(_moved);
  late SettingsRow _row = widget.start?.row ?? _first;
  Route<dynamic>? _top;
  bool _beside = false, _started = false;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) setState(() => _started = true);
    });
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _steps.outer = ReaderNavigation.of(context);
  }

  @override
  void dispose() {
    final steps = _steps;
    WidgetsBinding.instance.addPostFrameCallback((_) => steps.close());
    super.dispose();
  }

  void _moved() {
    if (!_steps.open.contains(_top)) {
      _top = null;
      if (!_beside) _row = _first;
    }
    if (_started && mounted) setState(() {});
  }

  bool get _deep =>
      _steps.open.isNotEmpty && !(_beside && _steps.open.last == _top);

  Future<bool> _back() async {
    final before = _steps.open.length;
    await _pages.currentState?.maybePop();
    return mounted && _steps.open.length < before;
  }

  Future<void> _choose(SettingsRow row) async {
    if (_beside) {
      while (_steps.open.isNotEmpty && !(row == _row && !_deep)) {
        if (!await _back()) return;
      }
      if (row == _row && (_top != null || row == _first)) return;
      if (row == _first) {
        setState(() => _row = row);
        _steps.outer?.current(widget.place(row));
        return;
      }
    }
    final route = _route(row, still: _beside);
    _top = route;
    _row = row;
    _steps.quiet = _beside ? route : null;
    await _pages.currentState?.push(route);
  }

  Route<void> _route(SettingsRow row, {required bool still}) =>
      _detail(widget.page(row), widget.place(row), still: still);

  Route<void> _detail(
    Widget page,
    ReaderLocation? place, {
    required bool still,
  }) => SettingsDetail<void>(
    sheet: false,
    reduced: still || MediaQuery.disableAnimationsOf(context),
    settings: RouteSettings(arguments: place),
    builder: (_) => page,
  );

  List<Route<void>> _starting() {
    final start = widget.start;
    final row = start == null || start.row == _first
        ? null
        : _detail(
            start.page ?? widget.page(start.row),
            widget.place(start.row),
            still: true,
          );
    _top = row;
    _steps.quiet = _beside ? row : null;
    return [
      _detail(
        _Root(list: _listed, page: widget.page(_first)),
        null,
        still: true,
      ),
      ?row,
      if (start?.above case final page?)
        _detail(page, start?.place, still: true),
    ];
  }

  Widget _listed() => widget.list(_beside ? _row : null, _choose);

  @override
  Widget build(BuildContext context) {
    _beside = _Room.of(context).beside;
    return PopScope(
      canPop: !_deep,
      onPopInvokedWithResult: (popped, _) {
        if (popped) return;
        final back = _back();
        _steps.outer?.deferClose(back);
        unawaited(back);
      },
      child: ReachTop(_laid, fades: false),
    );
  }

  Widget _laid(BuildContext context, double status) {
    final room = _Room.of(context);
    final pane = SizedBox(
      key: const ValueKey('page'),
      width: room.pane,
      child: Semantics(
        container: true,
        child: _pane(context, room.pane, status),
      ),
    );
    return Stack(
      fit: StackFit.expand,
      children: [
        Row(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            SizedBox(width: room.start),
            if (_beside) ...[
              SizedBox(width: room.list, child: _listed()),
              SizedBox(width: room.gap),
            ],
            pane,
          ],
        ),
        if (_beside && _shares(context))
          PositionedDirectional(
            top: status + 6,
            end: room.start + _Room._edge,
            child: const _Close(),
          ),
      ],
    );
  }

  Widget _pane(BuildContext context, double width, double status) {
    final around = MediaQuery.of(context);
    final tabs = TopMiddle.of(context) > 0 ? WideTabs.height + 6 : 0.0;
    return SettingsPane(
      clock: status,
      beside: _beside,
      top: _top,
      child: MediaQuery(
        data: around.copyWith(
          size: Size(math.max(600, width), around.size.height),
          padding: EdgeInsets.only(
            top: status + tabs,
            bottom: PhoneChrome.clearanceOf(context),
          ),
        ),
        child: Navigator(
          key: _pages,
          observers: [_steps],
          onGenerateInitialRoutes: (_, _) => _starting(),
        ),
      ),
    );
  }
}

bool _shares(BuildContext context) => TopMiddle.of(context) > 0;

class _Close extends StatelessWidget {
  const _Close();

  @override
  Widget build(BuildContext context) => Semantics(
    container: true,
    child: GlassSurface(
      child: circle(
        context.words.commonClose,
        Icons.close_rounded,
        () => Navigator.maybePop(
          Navigator.of(context, rootNavigator: true).context,
        ),
        flat: true,
      ),
    ),
  );
}

class _Room {
  const _Room._(this.start, this.list, this.gap, this.pane);

  factory _Room.of(BuildContext context) => _Room(
    MediaQuery.sizeOf(context).width,
    MediaQuery.textScalerOf(context).scale(17) / 17,
  );

  factory _Room(double width, double letters) {
    final free = width - 2 * WideRoom.side(width);
    if (width < WideRoom.columns) {
      final pane = math.min(free, column) + 2 * _edge;
      return _Room._((width - pane) / 2, 0, 0, pane);
    }
    final scale = letters.clamp(1.0, 1.25);
    final whole = math.min(free, _both);
    final list = (whole * .3).clamp(280.0, 340.0) * scale;
    return _Room._(
      (width - whole) / 2 - _edge,
      list + _edge,
      _apart - _edge,
      whole - list - _apart + 2 * _edge,
    );
  }

  static const column = 760.0, _both = 1130.0, _apart = 30.0, _edge = 16.0;
  final double start, list, gap, pane;

  bool get beside => list > 0;
}

class _Root extends StatelessWidget {
  const _Root({required this.list, required this.page});
  final Widget Function() list;
  final Widget page;

  @override
  Widget build(BuildContext context) =>
      SettingsPane.of(context)?.beside ?? false ? page : list();
}

class SettingsIndex extends StatelessWidget {
  const SettingsIndex(this.title, this.groups, {super.key});
  final String title;
  final List<Widget> groups;

  @override
  Widget build(BuildContext context) {
    final alone = SettingsPane.of(context);
    final status = alone?.clock ?? PhoneChrome.statusOf(context);
    return ToneGround(
      Tones.of(context).canvas,
      child: ClearTop(
        clock: status,
        child: ListView(
          primary: false,
          padding: EdgeInsetsDirectional.fromSTEB(
            16,
            status + 6,
            alone == null ? 0 : 16,
            PhoneChrome.clearanceOf(context) + 24,
          ),
          children: [
            SizedBox(
              height: TopRow.height(context),
              child: Row(
                children: [
                  Expanded(
                    child: Semantics(
                      header: true,
                      child: PhoneTitle(title, landscape: false),
                    ),
                  ),
                  if (alone != null || !_shares(context)) const _Close(),
                ],
              ),
            ),
            const SizedBox(height: 20),
            ...groups,
          ],
        ),
      ),
    );
  }
}
