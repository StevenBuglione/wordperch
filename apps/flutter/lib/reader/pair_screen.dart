import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/pairing.dart';
import '../data/reader_link.dart';
import '../data/this_device.dart';
import '../data/tv_people.dart';
import '../kit.dart';
import '../ui/couch/button.dart';
import '../ui/scan_code.dart';
import 'components.dart';
import 'cover_wall.dart';
import 'front/couch/connect.dart';
import 'i18n/language.dart';

class PairScreen extends StatefulWidget {
  const PairScreen(
    this.api,
    this.connected,
    this.changeServer, {
    this.lost = false,
    this.people,
    super.key,
  });
  final bool lost;
  final TvPeople? people;
  final Api api;
  final VoidCallback connected;
  final VoidCallback? changeServer;
  @override
  State<PairScreen> createState() => _PairScreen();
}

class _PairScreen extends State<PairScreen> {
  static const _look = Duration(milliseconds: 1500);
  late final pairing = Pairing(widget.api);
  late final Future<String?> _name = thisDeviceName();
  Json? offer;
  Timer? timer;
  Retold? errorSaid;
  String? get error => errorSaid?.call(shownWords);
  bool requesting = false, exchanging = false, renew = false, ended = false;
  @override
  void initState() {
    super.initState();
    unawaited(start());
  }

  Future<void> discard(Json value) async {
    try {
      await pairing.cancel(value);
    } on ApiFailure catch (_) {}
  }

  Future<void> start() async {
    if (requesting) return;
    if (exchanging) {
      renew = true;
      return;
    }
    requesting = true;
    timer?.cancel();
    final old = offer;
    renew = false;
    setState(() {
      errorSaid = null;
      offer = null;
    });
    try {
      if (old != null) await discard(old);
      if (!mounted) return;
      final value = await pairing.request(await _name ?? 'WordPerch TV');
      if (!mounted) {
        await discard(value);
        return;
      }
      setState(() => offer = value);
      schedule();
    } on Object catch (e) {
      if (mounted) setState(() => errorSaid = (_) => humanError(e));
    } finally {
      requesting = false;
    }
  }

  void schedule() {
    timer = Timer(_look, poll);
  }

  Future<void> poll() async {
    exchanging = true;
    try {
      final result = await pairing.exchange(offer!);
      if (!mounted) return;
      if (result == null) {
        if (!renew) schedule();
      } else {
        renew = false;
        offer = null;
        widget.connected();
      }
    } on Object catch (e) {
      if (e is ApiFailure && e.status == 404) {
        renew = ended = true;
      } else if (mounted) {
        setState(() => errorSaid = (_) => humanError(e));
      }
    } finally {
      exchanging = false;
      if (mounted && renew) unawaited(start());
    }
  }

  @override
  void dispose() {
    timer?.cancel();
    if (offer != null) unawaited(discard(offer!));
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final code = offer?['code'] as String?;
    final words = context.words;
    final before = widget.people?.before;
    return PopScope(
      canPop: before == null,
      onPopInvokedWithResult: (popped, _) {
        if (!popped) widget.people?.back();
      },
      child: CoverWall(
        widget.api,
        SafeArea(
          child: Row(
            children: [
              Expanded(
                child: SingleChildScrollView(
                  child: _Instructions(
                    error,
                    ended: ended,
                    lost: widget.lost,
                    buttons: [
                      CouchButton(
                        words.setupPairNewCode,
                        Icons.refresh,
                        start,
                        first: before == null,
                      ),
                      if (before case final one?)
                        CouchButton(
                          words.whoBackTo(one.name),
                          null,
                          () => widget.people?.back(),
                          first: true,
                        )
                      else if (widget.changeServer case final change?)
                        CouchButton(words.settingsUseOtherServer, null, change),
                    ],
                  ),
                ),
              ),
              gap(90),
              SizedBox(width: 520, child: _code(words, code)),
            ],
          ),
        ),
      ),
    );
  }

  Widget _code(ReaderStrings words, String? code) => Column(
    mainAxisAlignment: MainAxisAlignment.center,
    children: [
      ClipRRect(
        borderRadius: BorderRadius.circular(28),
        child: ColoredBox(
          color: Colors.white,
          child: SizedBox.square(
            dimension: 480,
            child: code == null
                ? null
                : ScanCode(
                    readerLink(widget.api, query: {'pair': code}).toString(),
                    words.setupPairQr,
                    side: 480,
                  ),
          ),
        ),
      ),
      gap(30),
      text(
        words.tvPairType,
        27,
        color: Tones.of(context).secondary,
        align: TextAlign.center,
        lines: 3,
      ),
      gap(16),
      Semantics(
        liveRegion: true,
        label: code,
        excludeSemantics: code != null,
        child: text(
          code == null
              ? '···· ····'
              : code.replaceFirstMapped(
                  RegExp(r'^(.{4})(.+)$'),
                  (m) => '${m[1]} ${m[2]}',
                ),
          57,
          weight: FontWeight.w700,
          lines: 1,
        ),
      ),
    ],
  );
}

class _Instructions extends StatelessWidget {
  const _Instructions(
    this.error, {
    required this.ended,
    required this.lost,
    required this.buttons,
  });
  final String? error;
  final bool ended, lost;
  final List<Widget> buttons;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final tones = Tones.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        const CouchBrand(),
        gap(26),
        Semantics(
          header: true,
          child: text(
            words.setupPairTitle,
            72,
            weight: FontWeight.w700,
            tracking: -1.4,
            height: 1.1,
          ),
        ),
        gap(16),
        text(
          lost ? words.tvSignInLost : words.setupPairCamera,
          31,
          color: lost ? tones.ink : tones.secondary,
        ),
        gap(40),
        for (final (i, step) in [
          words.setupPairStepPoint,
          words.accessPairStep,
          words.setupPairStepApprove,
        ].indexed)
          Padding(
            padding: const EdgeInsets.only(bottom: 22),
            child: Row(
              children: [
                CircleAvatar(
                  radius: 26,
                  backgroundColor: tones.ink.withValues(alpha: .12),
                  child: text('${i + 1}', 27, weight: FontWeight.w600),
                ),
                gap(22),
                Expanded(child: text(step, 29)),
              ],
            ),
          ),
        gap(26),
        if (error case final problem?)
          CouchProblem(problem)
        else
          Semantics(
            liveRegion: true,
            child: text(
              ended ? words.tvPairNew : words.setupPairWaiting,
              27,
              color: tones.secondary,
            ),
          ),
        gap(34),
        Wrap(spacing: 20, runSpacing: 16, children: buttons),
      ],
    );
  }
}
