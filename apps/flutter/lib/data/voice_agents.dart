import 'dart:typed_data';

import 'api.dart';
import 'api/models.g.dart';
import 'reader_account.dart';

export 'api/models.g.dart'
    show
        OwnerVoice,
        PluginPayer,
        SpeechVoice,
        VoiceAgentInfo,
        VoiceAgents,
        VoiceProblem;

VoiceAgentInfo voiceNamed(
  String name, {
  String id = '',
  String destination = '',
  bool? allowed,
}) => VoiceAgentInfo(
  id: id,
  name_: name,
  destination: destination,
  paidBy: PluginPayer.nobody,
  allowed: allowed,
  languages: const [],
  voices: const [],
  typed: true,
  interrupts: true,
  actions: const [],
);

extension Connectable on VoiceAgentInfo {
  bool get connectable => problem == VoiceProblem.signedOut && account != null;
  bool get reachable => problem == null || connectable || turnOn != null;
}

extension UsableVoices on VoiceAgents {
  bool get offered => off != true && agents.any((agent) => agent.reachable);

  OwnerVoice? get waiting =>
      agents.map((agent) => agent.turnOn).nonNulls.firstOrNull;

  Map<String?, List<VoiceAgentInfo>> get byProvider {
    final groups = <String?, List<VoiceAgentInfo>>{};
    for (final agent in agents) {
      (groups[agent.provider] ??= []).add(agent);
    }
    return groups;
  }

  List<VoiceAgentInfo> get ready => [
    for (final agent in agents)
      if (agent.problem == null) agent,
  ];

  VoiceAgentInfo? get current {
    final usable = ready;
    for (final agent in usable) {
      if (agent.id == chosen) return agent;
    }
    return usable.firstOrNull;
  }

  bool get choice {
    final agent = current;
    return agent != null &&
        (agents.where((agent) => agent.reachable).length > 1 ||
            agent.voices.isNotEmpty ||
            agent.allowed != null);
  }
}

VoiceAgents _told(Json listed) => VoiceAgents.fromJson({
  ...listed,
  'agents': [
    for (final agent in listed['agents'] as List)
      if (agent case {'saves': false})
        {...agent as Json, 'allowed': false}
      else
        agent,
  ],
});

class VoiceDesk {
  VoiceDesk(this.api, this.reader, this.offer);
  final Api api;
  final String reader;
  VoiceAgents offer;
  bool switches = true;

  static Future<VoiceDesk?> open(Api api, String reader) async {
    final desk = VoiceDesk(api, reader, const VoiceAgents(agents: []));
    try {
      await desk.refresh();
    } on Object catch (_) {
      return null;
    }
    return desk.offer.offered ? desk : null;
  }

  Future<VoiceAgents> turn({required bool on}) async {
    await ReaderAccount(api).change('voice.talk', on ? 'on' : 'off');
    return refresh();
  }

  Future<VoiceAgents> refresh() async {
    try {
      offer = _told(await api.get(Operation.getMeVoiceAgents, reader: reader));
      switches = true;
      return offer;
    } on ApiFailure catch (e) {
      if (e.status != 404) rethrow;
    }
    switches = false;
    final older = await api.get(Operation.getVoiceAvailability, reader: reader);
    final name = older['account'];
    return offer = VoiceAgents(
      agents: [
        if (older['available'] == true && name is String) voiceNamed(name),
      ],
    );
  }

  Future<void> turnOn(OwnerVoice voice) => api.call(
    Operation.setAdminOwnerVoice,
    path: {'agent': voice.id},
    body: OwnerVoiceChange(on: true, agreed: voice.version).toJson(),
  );

  Future<void> standBy() async {
    if (!switches) return;
    try {
      await api.call(Operation.readyMeVoice, reader: reader);
    } on Object catch (_) {
      return;
    }
  }

  Future<Uint8List> sample(
    VoiceAgentInfo agent,
    String? voice,
    String language,
  ) async {
    final reply = await api.call(
      Operation.sampleMeVoiceAgent,
      path: {'agent': agent.id},
      reader: reader,
      body: VoiceSampleRequest(voice: voice, language: language).toJson(),
      requestTimeout: const Duration(seconds: 60),
      limit: 2 * 1024 * 1024,
    );
    return reply.bytes;
  }

  Future<VoiceAgents> change(
    VoiceAgentInfo agent, {
    required bool allowed,
    String? voice,
  }) async => offer = _told(
    await api.get(
      Operation.setMeVoiceAgent,
      path: {'agent': agent.id},
      reader: reader,
      body: VoiceAgentChange(
        allowed: allowed,
        destination: agent.destination,
        saves: allowed,
        chosen: allowed,
        voice: voice,
      ).toJson(),
    ),
  );
}
