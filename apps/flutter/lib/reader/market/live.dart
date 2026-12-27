import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/marketplace.dart';
import '../admin/common.dart';
import '../i18n/language.dart';
import '../settings/fresh.dart';
import '../settings/heading.dart';

class MarketPage extends StatelessWidget {
  const MarketPage(
    this.title,
    this.children, {
    this.pictured = false,
    super.key,
  });
  final bool pictured;
  final String title;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) => displayOf(context).mobile
      ? FreshScope(
          child: PhoneSettingsPage(title, children, pictured: pictured),
        )
      : PreferencePage(
          title,
          Align(
            alignment: Alignment.topCenter,
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 720),
              child: ListView(
                padding: flowInsets(context, const EdgeInsets.all(18)),
                children: children,
              ),
            ),
          ),
        );
}

class Live<T extends Object> extends StatefulWidget {
  const Live({
    required this.load,
    required this.builder,
    this.busy,
    this.seen,
    super.key,
  });
  final Future<T> Function() load;
  final bool Function(T value)? busy;
  final void Function(T? before, T now)? seen;
  final Widget Function(BuildContext context, T value, LiveState<T> live)
  builder;

  @override
  State<Live<T>> createState() => LiveState<T>();
}

class LiveState<T extends Object> extends State<Live<T>>
    with KeepsFresh<Live<T>> {
  Timer? _timer;
  T? _value;
  Retold? _failureSaid;
  String? get _failure => _failureSaid?.call(shownWords);
  bool changing = false;
  int _turn = 0;

  @override
  void initState() {
    super.initState();
    unawaited(reload());
  }

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  void _take(T value) {
    final before = _value;
    setState(() {
      _value = value;
      _failureSaid = null;
    });
    widget.seen?.call(before, value);
    if (widget.busy?.call(value) ?? false) _again(const Duration(seconds: 1));
  }

  void _again(Duration wait) {
    _timer?.cancel();
    _timer = Timer(wait, reload);
  }

  @override
  Future<void> look() => reload();

  Future<void> reload() async {
    if (!mounted || changing) return;
    _timer?.cancel();
    final turn = ++_turn;
    try {
      final value = await widget.load();
      if (mounted && turn == _turn) _take(value);
    } on Object catch (e) {
      if (!mounted || turn != _turn) return;
      if (e is ApiFailure && e.code == 'owner_required') {
        const OwnerExpired().dispatch(context);
      }
      setState(() => _failureSaid = (_) => humanError(e));
      if (_value != null) _again(const Duration(seconds: 5));
    }
  }

  Future<bool> change(Future<T?> Function() work) async {
    if (!mounted || changing) return false;
    _timer?.cancel();
    _turn++;
    setState(() => changing = true);
    T? after;
    var worked = true;
    try {
      after = await work();
    } on Object catch (e) {
      worked = false;
      if (mounted) toast(context, humanError(e));
    }
    if (!mounted) return worked;
    setState(() => changing = false);
    if (after != null) {
      _take(after);
    } else {
      await reload();
    }
    return worked;
  }

  @override
  Widget build(BuildContext context) {
    final value = _value;
    if (value != null) return widget.builder(context, value, this);
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 40),
      child: _failure == null
          ? Center(
              child: CircularProgressIndicator.adaptive(
                semanticsLabel: context.words.marketTitle,
              ),
            )
          : Notice(_failure!, retry: reload),
    );
  }
}

typedef ShopState = LiveState<Marketplace>;
