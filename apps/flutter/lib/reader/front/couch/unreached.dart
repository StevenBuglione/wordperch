import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/api.dart';
import '../../../data/reach.dart';
import '../../../domain/barrier.dart';
import '../../../kit.dart';
import '../../../ui/couch/button.dart';
import '../../../ui/couch/glass.dart';
import '../../components.dart';
import '../../i18n/language.dart';
import 'look.dart';

typedef _Action = ({String name, VoidCallback run});

extension BarrierWords on Barrier {
  String title(ReaderStrings words) => switch (this) {
    Barrier.offline => words.tvReachOffline,
    Barrier.tailscaleOff => words.tvReachTailscaleOff,
    Barrier.tailscaleMissing ||
    Barrier.tailscaleNoStore => words.tvReachTailscaleMissing,
  };

  String note(ReaderStrings words) => switch (this) {
    Barrier.offline => words.tvReachOfflineNote,
    Barrier.tailscaleOff => words.tvReachTailscaleOffNote,
    Barrier.tailscaleMissing ||
    Barrier.tailscaleNoStore => words.tvReachTailscaleMissingNote,
  };

  _Action? _help(ReaderStrings words, Reach reach) => switch (this) {
    Barrier.offline => (
      name: words.tvReachNetworkSettings,
      run: () => unawaited(reach.openNetwork()),
    ),
    Barrier.tailscaleOff => (
      name: words.addressOpenTailscale,
      run: () => unawaited(reach.openTailscale()),
    ),
    Barrier.tailscaleMissing => (
      name: words.tvReachGetTailscale,
      run: () => unawaited(reach.openStore()),
    ),
    Barrier.tailscaleNoStore => null,
  };
}

class CouchFailure extends StatelessWidget {
  const CouchFailure(
    this.api,
    this.error,
    this.again, {
    this.other,
    this.reach,
    super.key,
  });
  final Api api;
  final Object error;
  final VoidCallback again;
  final VoidCallback? other;
  final Reach? reach;

  static bool silent(Object? error) =>
      error is ApiFailure &&
      (error.status == 0 ||
          error.unavailable && error.code == 'http_${error.status}');

  @override
  Widget build(BuildContext context) => silent(error)
      ? Unreached(api, again, other: other, reach: reach)
      : Notice(humanError(error), retry: again, alternative: other);
}

class Unreached extends StatefulWidget {
  const Unreached(
    this.api,
    this.again, {
    this.other,
    this.reach,
    this.asking = false,
    this.first = true,
    super.key,
  });
  final Api api;
  final VoidCallback again;
  final VoidCallback? other;
  final Reach? reach;
  final bool asking, first;

  static const late = Duration(seconds: 4);
  static const pauses = [2, 3, 5, 8, 12];

  @override
  State<Unreached> createState() => _UnreachedState();
}

class _UnreachedState extends State<Unreached> {
  late final _reach = widget.reach ?? Reach();
  late final AppLifecycleListener _life;
  late final void Function() _quiet;
  Timer? _next;
  int _tries = 0;
  bool _looking = false, _missed = false, _known = false;
  Barrier? _barrier;

  @override
  void initState() {
    super.initState();
    _life = AppLifecycleListener(onResume: _now);
    _quiet = _reach.listen(_now);
    if (widget.asking) {
      _next = Timer(Unreached.late, _look);
    } else {
      unawaited(_name());
      _plan();
    }
  }

  @override
  void dispose() {
    _next?.cancel();
    _quiet();
    _life.dispose();
    super.dispose();
  }

  void _plan() {
    _next?.cancel();
    final pauses = Unreached.pauses;
    final pause = pauses[_tries.clamp(0, pauses.length - 1)];
    _tries++;
    _next = Timer(Duration(seconds: pause), _look);
  }

  void _now() {
    if (widget.asking && !_known) return;
    _tries = 0;
    _look();
  }

  Future<void> _name() async {
    final found = await _reach.barrier(widget.api.server);
    if (!mounted || _known && found == _barrier) return;
    setState(() {
      _known = true;
      _barrier = found;
    });
  }

  Future<bool> _answers() async {
    try {
      await widget.api.call(
        Operation.currentDisplay,
        allow: const {401, 403},
        requestTimeout: const Duration(seconds: 8),
      );
      return true;
    } on ApiFailure catch (failure) {
      return !failure.unavailable;
    }
  }

  void _look() {
    if (_looking) {
      _missed = true;
      return;
    }
    unawaited(_lookOnce());
  }

  Future<void> _lookOnce() async {
    _looking = true;
    _missed = false;
    _next?.cancel();
    final before = _barrier;
    final answers = widget.asking ? null : _answers();
    await _name();
    if (!mounted) return;
    final through = answers == null
        ? before != null && _barrier == null
        : await answers;
    if (!mounted) return;
    _looking = false;
    if (through) widget.again();
    if (!mounted) return;
    if (_missed) {
      _look();
    } else {
      _plan();
    }
  }

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final barrier = _barrier;
    if (barrier == null && widget.asking) {
      return const Center(child: CircularProgressIndicator.adaptive());
    }
    if (!_known) return const CouchWaiting();
    final again = (name: words.commonTryAgain, run: widget.again);
    final help = barrier == null ? again : barrier._help(words, _reach);
    final change = switch (widget.other) {
      final run? => (name: words.appChangeServer, run: run),
      null => null,
    };
    return _Card(
      title: barrier?.title(words) ?? words.serverUnreachable,
      note: barrier?.note(words) ?? words.serverUnreachableNote,
      actions: help == null && change == null ? [again] : [?help, ?change],
      first: widget.first,
    );
  }
}

class _Card extends StatelessWidget {
  const _Card({
    required this.title,
    required this.note,
    required this.actions,
    required this.first,
  });
  final String title, note;
  final List<_Action> actions;
  final bool first;

  @override
  Widget build(BuildContext context) => Center(
    child: SingleChildScrollView(
      padding: const EdgeInsets.symmetric(vertical: 48),
      child: SizedBox(
        width: 820,
        child: CouchGlass(
          radius: 48,
          child: Padding(
            padding: const EdgeInsets.fromLTRB(44, 48, 44, 44),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 12),
                  child: Semantics(
                    liveRegion: true,
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Semantics(
                          header: true,
                          child: text(
                            title,
                            44,
                            weight: FontWeight.w700,
                            tracking: -.6,
                            height: 1.15,
                          ),
                        ),
                        gap(16),
                        text(
                          note,
                          CouchSize.body,
                          color: Tones.of(context).secondary,
                          height: 1.36,
                        ),
                      ],
                    ),
                  ),
                ),
                gap(40),
                for (final (i, action) in actions.indexed) ...[
                  if (i > 0) gap(18),
                  CouchButton(
                    action.name,
                    null,
                    action.run,
                    first: first && i == 0,
                    wide: true,
                  ),
                ],
              ],
            ),
          ),
        ),
      ),
    ),
  );
}
