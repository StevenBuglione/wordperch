import 'package:material_ui/material_ui.dart';

import '../data/location.dart';
export '../data/location.dart';

abstract interface class LeavesQuietly {
  void leaveQuietly({required bool quiet});
}

class ReaderNavigation extends NavigatorObserver {
  ReaderNavigation(this.browser) {
    browser?.listen(_pop);
  }
  final BrowserHistory? browser;
  final _pages = <Route<dynamic>, ReaderLocation>{};
  ReaderLocation _root = ReaderLocation.home;
  int _depth = 0, _pops = 0;
  bool _appBack = false, _handling = false, _closed = false;
  VoidCallback? _above;
  Visit? visit;
  ValueChanged<ReaderLocation>? shown;
  final _open = <Route<dynamic>>[];
  final frontPage = ValueNotifier<Route<dynamic>?>(null);
  final covered = ValueNotifier(false);
  final _lids = <Route<dynamic>>{};
  void close() {
    _closed = true;
    visit = null;
    shown = null;
    browser?.listen(null);
  }

  static ReaderNavigation? of(BuildContext context) => Navigator.of(
    context,
  ).widget.observers.whereType<ReaderNavigation>().firstOrNull;

  List<ReaderLocation> get _addresses => [
    if (_root.key != 'home' &&
        !const {'setup', 'admin', 'signin'}.contains(_root.key))
      ReaderLocation.home,
    _root,
    ..._pages.values,
    if (_above != null) _pages.values.lastOrNull ?? _root,
  ];

  Route<dynamic>? get base => _open.firstOrNull;
  List<Route<dynamic>> get above => [..._open.skip(1)];

  ReaderLocation? get collection {
    final current = _pages.keys.lastOrNull?.settings.arguments;
    return current is ReaderLocation && current.key == 'shelf' ? current : null;
  }

  void cover(VoidCallback? leave) {
    _above = leave;
    _sync();
  }

  bool get covering => _above != null;

  bool uncover() {
    final leave = _above;
    leave?.call();
    return leave != null;
  }

  static bool settled(String? key) =>
      const {'settings', 'admin', 'inbox'}.contains(key);

  bool get inSettings => settled(_pages.values.lastOrNull?.key);

  ReaderLocation get address => _addresses.last;

  bool showingBook(String id) {
    final parts = address.parts;
    return parts.length == 2 && parts.first == 'book' && parts.last == id;
  }

  void root(ReaderLocation value) {
    if (_depth != 0 && value.hash == _root.hash && value.title == _root.title) {
      return;
    }
    _root = value;
    _sync();
  }

  void current(ReaderLocation value) {
    if (_pages.isEmpty) {
      root(value);
      return;
    }
    _pages[_pages.keys.last] = value;
    _sync();
  }

  void step(Route<dynamic> route, ReaderLocation place) {
    _pages[route] = place;
    _sync();
  }

  void unstep(Iterable<Route<dynamic>> routes) {
    final before = _pages.length;
    [...routes].forEach(_pages.remove);
    if (_pages.length != before) _sync();
  }

  @override
  void didPush(Route<dynamic> route, Route<dynamic>? previousRoute) {
    if (route is PageRoute) frontPage.value = (_open..add(route)).last;
    if (route is PopupRoute) covered.value = (_lids..add(route)).isNotEmpty;
    if (route.settings.arguments case final ReaderLocation location) {
      _pages[route] = location;
      _sync();
    }
  }

  @override
  void didPop(Route<dynamic> route, Route<dynamic>? previousRoute) {
    _pops++;
    if (_lids.remove(route)) covered.value = _lids.isNotEmpty;
    _open.remove(route);
    frontPage.value = _open.lastOrNull;
    if (_pages.remove(route) != null) _sync();
  }

  @override
  void didRemove(Route<dynamic> route, Route<dynamic>? previousRoute) =>
      didPop(route, previousRoute);

  @override
  void didReplace({Route<dynamic>? newRoute, Route<dynamic>? oldRoute}) {
    final at = _open.indexWhere((route) => route == oldRoute);
    if (at >= 0) _open.removeAt(at);
    if (newRoute is PageRoute) {
      _open.insert(at < 0 ? _open.length : at, newRoute);
    }
    frontPage.value = _open.lastOrNull;
  }

  void _sync() {
    if (!_closed) shown?.call(_addresses.lastOrNull ?? ReaderLocation.home);
    final web = browser;
    if (web == null || _closed || _handling || _appBack) return;
    final addresses = _addresses;
    if (_depth == 0) web.replace(++_depth, addresses.first);
    if (addresses.length < _depth) {
      _appBack = true;
      web.go(addresses.length - _depth);
      return;
    }
    while (_depth < addresses.length) {
      final item = addresses[_depth];
      web.push(++_depth, item);
    }
    web.replace(_depth, addresses.last);
  }

  (int?, ReaderLocation, bool)? _askedMeanwhile;
  Future<void>? _pendingClose;
  void deferClose(Future<void> operation) {
    if (_handling) _pendingClose = operation;
  }

  Future<bool> _attemptPop(NavigatorState nav, {required bool shown}) async {
    if (uncover()) return true;
    _pendingClose = null;
    final front = frontPage.value;
    final quiet = shown && front is LeavesQuietly && front?.isCurrent == true
        ? front! as LeavesQuietly
        : null;
    quiet?.leaveQuietly(quiet: true);
    try {
      final handled = await nav.maybePop();
      await _pendingClose;
      return handled;
    } finally {
      quiet?.leaveQuietly(quiet: false);
      _pendingClose = null;
    }
  }

  Future<void> _pop(
    int? target,
    ReaderLocation requested, {
    bool shown = false,
  }) async {
    final nav = navigator;
    if (_closed || nav == null) return;
    if (_appBack) {
      _appBack = false;
      _depth = target ?? _addresses.length;
      _sync();
      return;
    }
    if (_handling) {
      _askedMeanwhile = (target, requested, shown);
      return;
    }
    _handling = true;
    try {
      if (target != null && target < _depth) {
        _depth = target;
        while (!_closed && _addresses.length > target) {
          final before = _addresses.length;
          final popped = await _attemptPop(nav, shown: shown);
          if (!popped || before == _addresses.length) break;
        }
        if (!_closed && _addresses.length > target) {
          browser?.replace(target, _addresses[target - 1]);
        }
      } else {
        if (requested.hash != _addresses.last.hash) {
          uncover();
          if (const {
                'home',
                'library',
                'notebook',
                'highlights',
                'search',
                'series',
                'authors',
              }.contains(requested.key) ||
              (requested.key == 'chats' && requested.id == null)) {
            while (!_closed && nav.canPop()) {
              final before = _pops;
              if (!await _attemptPop(nav, shown: shown) || before == _pops) {
                return;
              }
            }
          }
          if (!_closed) await visit?.call(requested);
        }
        _depth = _addresses.length;
      }
    } finally {
      _handling = false;
      final next = _askedMeanwhile;
      _askedMeanwhile = null;
      if (next case (
        final target,
        final requested,
        final shown,
      ) when !_closed) {
        await _pop(target, requested, shown: shown);
      } else {
        _sync();
      }
    }
  }
}
