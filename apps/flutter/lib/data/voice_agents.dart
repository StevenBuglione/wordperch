import 'api.dart';
import 'api/models.g.dart';

export 'api/models.g.dart'
    show PluginPayer, VoiceAgentInfo, VoiceAgents, VoiceProblem;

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

extension UsableVoices on VoiceAgents {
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
        (ready.length > 1 || agent.voices.isNotEmpty || agent.allowed != null);
  }
}

class VoiceDesk {
  VoiceDesk(this.api, this.reader, this.offer);
  final Api api;
  final String reader;
  VoiceAgents offer;

  static Future<VoiceDesk?> open(Api api, String reader) async {
    final desk = VoiceDesk(api, reader, const VoiceAgents(agents: []));
    try {
      await desk.refresh();
    } on Object catch (_) {
      return null;
    }
    return desk.offer.current == null ? null : desk;
  }

  Future<VoiceAgents> refresh() async {
    try {
      return offer = VoiceAgents.fromJson(
        await api.get(Operation.getMeVoiceAgents, reader: reader),
      );
    } on ApiFailure catch (e) {
      if (e.status != 404) rethrow;
    }
    final older = await api.get(Operation.getVoiceAvailability, reader: reader);
    final name = older['account'];
    return offer = VoiceAgents(
      agents: [
        if (older['available'] == true && name is String) voiceNamed(name),
      ],
    );
  }

  Future<VoiceAgents> change(
    VoiceAgentInfo agent, {
    required bool allowed,
    String? voice,
  }) async => offer = VoiceAgents.fromJson(
    await api.get(
      Operation.setMeVoiceAgent,
      path: {'agent': agent.id},
      reader: reader,
      body: VoiceAgentChange(
        allowed: allowed,
        destination: agent.destination,
        chosen: allowed,
        voice: voice,
      ).toJson(),
    ),
  );
}
