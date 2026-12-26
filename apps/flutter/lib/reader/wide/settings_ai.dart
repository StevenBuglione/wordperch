import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../data/ai_accounts.dart';
import '../../data/voice_agents.dart';
import '../../kit.dart';
import '../../ui/orb_light.dart' show OrbColors;
import '../components.dart';
import '../i18n/language.dart';
import '../i18n/language_names.dart';
import '../intelligence/account_detail.dart';
import '../intelligence/provider_tile.dart';
import '../library_session.dart';
import '../live/beat.dart';
import '../live/motion.dart';
import '../live/orb.dart';
import '../server/live_tile.dart';
import '../server/settings_list.dart';
import '../settings/heading.dart';
import '../slots.dart';
import '../voice/live.dart';
import '../voice/voice_colors.dart';
import 'settings_pill.dart';

class AiAccountsCard extends StatefulWidget {
  const AiAccountsCard(this.session, this.changed, {super.key});
  final LibrarySession session;
  final VoidCallback changed;

  @override
  State<AiAccountsCard> createState() => _AiAccountsCardState();
}

class _AiAccountsCardState extends State<AiAccountsCard> {
  late final _store = AiAccounts(widget.session.api, widget.session.reader.id);
  late Future<AccountList> _found = _store.list();

  void _look() => setState(() {
    _found = _store.list();
  });

  Future<void> _open(Widget page) async {
    await openPreference<void>(context, page);
    if (!mounted) return;
    _look();
    widget.changed();
  }

  Widget _account(AccountList list, AiAccount one) {
    final w = context.words;
    final joins = one.canStart && !one.linked && list.personal;
    void open() => unawaited(
      _open(AccountDetail(_store, one.id, widget.session.reader.name, list)),
    );
    final mark = ProviderTile(one, side: ListMeasure.tile);
    return joins
        ? PillLine(
            one.label,
            w.optionsAiConnectButton,
            open,
            detail: _state(w, one),
            leading: mark,
          )
        : SettingsLine(
            one.label,
            detail: _state(w, one),
            leading: mark,
            open: one.available ? open : null,
          );
  }

  static String _state(ReaderStrings w, AiAccount one) => switch (one.state) {
    'connected' => w.wideAiConnected,
    'other_account' => w.wideAiOther,
    'needs_sign_in' => one.key ? w.wideAiKey : w.wideAiAgain,
    'signed_out' => w.wideAiOut,
    'not_for_you' => one.reason ?? w.wideAiNotYours,
    _ => w.wideAiUnavailable,
  };

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return FutureBuilder(
      future: _found,
      builder: (context, found) => SettingsGroup([
        if (found.hasError)
          PillLine(
            w.phoneAiAccounts,
            w.commonTryAgain,
            _look,
            detail: humanError(found.error!),
            leading: const LiveTile(ServerPlace.ai),
          )
        else if (found.data case final list?)
          for (final one in list.all) _account(list, one),
        SettingsLine(
          found.data?.all.isEmpty ?? true
              ? w.phoneAiAccounts
              : w.wideAiAllAccounts,
          leading: const LiveTile(ServerPlace.ai),
          open: () => unawaited(_open(aiAccountsPage(widget.session))),
        ),
      ], title: w.phoneAiAccounts),
    );
  }
}

class VoiceCard extends StatelessWidget {
  const VoiceCard({
    required this.offer,
    required this.turn,
    required this.choose,
    this.problem,
    super.key,
  });
  final VoiceAgents offer;
  final ValueChanged<bool>? turn;
  final VoidCallback choose;
  final String? problem;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final on = offer.off != true;
    final agent = offer.current;
    final voice = agent?.voices.where((v) => v.id == agent.voice).firstOrNull;
    final about = [
      ?voice?.description,
      if (agent != null && voice != null)
        ?voiceLanguage(w, agent.voices, voice),
    ].join(', ');
    return SettingsGroup(
      [
        if (on)
          Padding(
            padding: const EdgeInsets.fromLTRB(20, 24, 20, 20),
            child: Column(
              children: [
                ExcludeSemantics(
                  child: RestingOrb(voiceColors(agent, voice?.id), size: 124),
                ),
                gap(14),
                text(
                  voice?.name_ ?? agent?.name_ ?? w.talkChoose,
                  24,
                  bold: true,
                  tracking: -.5,
                  align: TextAlign.center,
                ),
                if (about.isNotEmpty)
                  text(
                    about,
                    15,
                    color: muted,
                    tracking: -.15,
                    align: TextAlign.center,
                  ),
                gap(10),
                PillButton(w.wideVoiceChoose, choose),
                if (offer.waiting case final waiting?)
                  text(
                    w.talkAlsoTurnOn(waiting.name_),
                    13,
                    color: muted,
                    align: TextAlign.center,
                  ),
              ],
            ),
          ),
        if (turn case final change?)
          SettingsSwitch(
            w.talkTitle,
            change,
            on: on,
            leading: const LiveTile(ServerPlace.voice),
          ),
      ],
      title: w.talkVoice,
      footer: problem ?? (on ? w.talkNote : w.talkOff),
      indent: 0,
    );
  }
}

class RestingOrb extends StatefulWidget {
  const RestingOrb(this.colors, {required this.size, super.key});
  final OrbColors colors;
  final double size;

  @override
  State<RestingOrb> createState() => _RestingOrbState();
}

class _RestingOrbState extends State<RestingOrb> {
  late final _orb = LiveMotion(widget.colors);
  late final _beat = Beat(_tick, () => 30);
  bool _still = false;

  bool _tick(Duration since) {
    _orb.still = _still;
    return _orb.advance(
      math.min(since.inMicroseconds / 1e6, .05),
      LivePhase.listening,
      input: 0,
      output: 0,
    );
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _still = MediaQuery.disableAnimationsOf(context);
    final seen =
        TickerMode.valuesOf(context).enabled &&
        (ModalRoute.isCurrentOf(context) ?? true);
    seen ? _beat.start() : _beat.stop();
  }

  @override
  void didUpdateWidget(RestingOrb old) {
    super.didUpdateWidget(old);
    _orb.wear(widget.colors);
  }

  @override
  void dispose() {
    _beat.stop();
    _orb.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => LiveOrb(_orb, size: widget.size);
}
