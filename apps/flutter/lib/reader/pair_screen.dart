import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/pairing.dart';
import '../data/reader_link.dart';
import '../data/this_device.dart';
import '../kit.dart';
import '../ui/scan_code.dart';
import 'components.dart';
import 'cover_wall.dart';
import 'i18n/language.dart';

class PairScreen extends StatefulWidget {
  const PairScreen(this.api, this.connected, this.changeServer, {super.key});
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
  String? error;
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
      error = null;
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
      if (mounted) setState(() => error = humanError(e));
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
        setState(() => error = humanError(e));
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
    return CoverWall(
      widget.api,
      FittedBox(
        child: SizedBox(
          width: 1920,
          height: 1080,
          child: Stack(
            children: [
              const Positioned(
                left: 90,
                top: 250,
                width: 820,
                child: _Instructions(),
              ),
              Positioned(
                left: 1270,
                top: 180,
                width: 560,
                child: Column(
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
                                  readerLink(
                                    widget.api,
                                    query: {'pair': code},
                                  ).toString(),
                                  context.words.setupPairQr,
                                  side: 480,
                                ),
                        ),
                      ),
                    ),
                    gap(28),
                    Text(
                      context.words.tvPairType,
                      textAlign: TextAlign.center,
                      style: type(24, color: muted, height: 1.3),
                      maxLines: 3,
                    ),
                    gap(28),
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
                        44,
                        bold: true,
                        phone: PhoneText.page,
                      ),
                    ),
                  ],
                ),
              ),
              Positioned(
                left: 90,
                top: 900,
                width: 1040,
                child: Row(
                  children: [
                    CircleAvatar(
                      backgroundColor: error == null ? white : Colors.redAccent,
                      radius: 7,
                    ),
                    gap(14),
                    Expanded(
                      child: Semantics(
                        liveRegion: true,
                        child: text(
                          error ??
                              (ended
                                  ? context.words.tvPairNew
                                  : context.words.setupPairWaiting),
                          24,
                          color: muted,
                          phone: PhoneText.heading,
                        ),
                      ),
                    ),
                  ],
                ),
              ),
              Positioned(
                right: 90,
                bottom: 60,
                child: Row(
                  children: [
                    action(
                      context.words.setupPairNewCode,
                      Icons.refresh,
                      start,
                      first: true,
                      tv: true,
                    ),
                    if (widget.changeServer != null) ...[
                      gap(16),
                      action(
                        context.words.settingsUseOtherServer,
                        null,
                        widget.changeServer!,
                        tv: true,
                      ),
                    ],
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _Instructions extends StatelessWidget {
  const _Instructions();
  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      text('WordPerch', 30, bold: true, phone: PhoneText.title),
      gap(28),
      Semantics(
        header: true,
        child: text(context.words.settingsScanToSignIn, 56, bold: true),
      ),
      gap(28),
      text(
        context.words.clientUseYourPhoneSCamera,
        30,
        color: muted,
        phone: PhoneText.title,
      ),
      gap(40),
      for (final step in [
        context.words.setupPairStepPoint,
        context.words.accessPairStep,
        context.words.setupPairStepApprove,
      ].indexed)
        Padding(
          padding: const EdgeInsets.only(bottom: 18),
          child: Row(
            children: [
              CircleAvatar(
                radius: 22,
                backgroundColor: glass,
                child: text(
                  '${step.$1 + 1}',
                  24,
                  bold: true,
                  phone: PhoneText.heading,
                ),
              ),
              gap(18),
              Expanded(child: text(step.$2, 26, phone: PhoneText.heading)),
            ],
          ),
        ),
    ],
  );
}
