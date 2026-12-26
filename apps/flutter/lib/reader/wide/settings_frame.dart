import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/ground.dart';
import '../collection_chrome.dart';
import '../i18n/language.dart';
import '../phone_chrome.dart';
import '../primary_bar.dart';
import 'keys.dart';

class SettingsFrame extends StatefulWidget {
  const SettingsFrame(this.nav, this.bar, this.page, {super.key});
  final PrimaryBar Function(BuildContext context) nav;
  final WidgetBuilder bar;
  final Widget page;

  @override
  State<SettingsFrame> createState() => _SettingsFrameState();
}

class _SettingsFrameState extends State<SettingsFrame> {
  final _page = GlobalKey();
  final _find = FocusNode(debugLabel: 'Find a setting');

  @override
  void dispose() {
    _find.dispose();
    super.dispose();
  }

  List<WideKey> _keys(BuildContext context) {
    final words = context.words;
    return [
      for (final key in wideKeys(context, widget.nav(context), foldable: false))
        key.name == words.appTabSearch
            ? (
                name: words.wideSettingsFind,
                shown: key.shown,
                keys: key.keys,
                run: _find.requestFocus,
              )
            : key,
    ];
  }

  @override
  Widget build(BuildContext context) {
    final page = SettingsFind(
      _find,
      child: KeyedSubtree(key: _page, child: widget.page),
    );
    if (!displayOf(context).roomy) {
      return CollectionDock.browse(context, page, bar: widget.bar);
    }
    final screen = MediaQuery.paddingOf(context);
    final canvas = Tones.of(context).canvas;
    return Scaffold(
      backgroundColor: canvas,
      resizeToAvoidBottomInset: false,
      body: ToneGround(
        canvas,
        child: WideKeys(
          _keys(context),
          back: () => unawaited(Navigator.maybePop(context)),
          child: PhoneChrome(
            button: null,
            status: screen.top > 0 ? screen.top : 14,
            clearance: math.max(20, screen.bottom + 8),
            child: page,
          ),
        ),
      ),
    );
  }
}

class SettingsFind extends InheritedWidget {
  const SettingsFind(this.focus, {required super.child, super.key});
  final FocusNode focus;

  static FocusNode? of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<SettingsFind>()?.focus;

  @override
  bool updateShouldNotify(SettingsFind old) => old.focus != focus;
}
