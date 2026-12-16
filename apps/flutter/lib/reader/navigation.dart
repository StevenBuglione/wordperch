import 'package:flutter/material.dart';
import '../data/location.dart';
export '../data/location.dart';

/// Observe the existing imperative reader stack. Overlays and local editing
/// states have no address. Browser Back closes those before leaving the page.
class ReaderNavigation extends NavigatorObserver {
  ReaderNavigation(this.browser) {
    browser?.listen(_pop);
  }
  final BrowserHistory? browser;
  final _pages = <Route<dynamic>, ReaderLocation>{};
  ReaderLocation _root = ReaderLocation.home;
  int _depth = 0, _pops = 0;
  bool _appBack = false, _handling = false, _closed = false;
  Visit? visit;
  void close() {
    _closed = true;
    visit = null;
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
  ];

  bool showingBook(String id) {
    final parts = _addresses.last.parts;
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

  @override
  void didPush(Route<dynamic> route, Route<dynamic>? previousRoute) {
    if (route.settings.arguments case final ReaderLocation location) {
      _pages[route] = location;
      _sync();
    }
  }

  @override
  void didPop(Route<dynamic> route, Route<dynamic>? previousRoute) {
    _pops++;
    if (_pages.remove(route) != null) _sync();
  }

  @override
  void didRemove(Route<dynamic> route, Route<dynamic>? previousRoute) =>
      didPop(route, previousRoute);

  void _sync() {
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

  // PopScope can finish asynchronously after saving a checkpoint or
  // resolving a conflict. Wait for that decision before unwinding another
  // route. A veto or an editor which only dismissed a panel stops the walk.
  Future<void>? _pendingClose;
  void deferClose(Future<void> operation) {
    if (_handling) _pendingClose = operation;
  }

  Future<bool> _attemptPop(NavigatorState nav) async {
    _pendingClose = null;
    try {
      final handled = await nav.maybePop();
      await _pendingClose;
      return handled;
    } finally {
      _pendingClose = null;
    }
  }

  Future<void> _pop(int? target, ReaderLocation requested) async {
    final nav = navigator;
    if (_closed || nav == null) return;
    if (_appBack) {
      _appBack = false;
      _depth = target ?? _addresses.length;
      _sync();
      return;
    }
    if (_handling) return;
    _handling = true;
    try {
      if (target != null && target < _depth) {
        _depth = target;
        while (!_closed && _addresses.length > target) {
          final before = _addresses.length;
          final popped = await _attemptPop(nav);
          if (!popped || before == _addresses.length) break;
        }
        if (!_closed && _addresses.length > target) {
          browser?.replace(target, _addresses[target - 1]);
        }
      } else {
        // Forward, a link in another page or an address typed in this tab.
        if (requested.hash != _addresses.last.hash) {
          // A root link changes the workspace underneath routes without
          // addresses too. Let each route handle unsaved edits or veto Back.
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
              if (!await _attemptPop(nav) || before == _pops) return;
            }
          }
          if (!_closed) await visit?.call(requested);
        }
        _depth = _addresses.length;
      }
    } finally {
      _handling = false;
      _sync();
    }
  }
}
