import 'setup_plan.dart';

export 'setup_plan.dart' show SetupPart;

enum OwnerPlace {
  overview(''),
  libraries('libraries'),
  readers('readers'),
  identity('sign-in'),
  home('home'),
  intelligence('ai'),
  plugins('plugins'),
  jobs('jobs'),
  keys('keys'),
  feedback('feedback'),
  settings('settings'),
  backups('backups'),
  problems('problems'),
  advanced('advanced'),
  automations('automations'),
  customPlugins('custom-plugins'),
  music('music'),
  video('video'),
  address('address'),
  updates('updates'),
  helpers('helpers');

  const OwnerPlace(this.path);
  final String path;

  static const wide = [
    overview,
    libraries,
    readers,
    identity,
    home,
    intelligence,
    plugins,
    jobs,
    keys,
    feedback,
    settings,
  ];
  static const server = [
    readers,
    libraries,
    music,
    video,
    plugins,
    address,
    backups,
    updates,
    problems,
    advanced,
  ];
  static const inAdvanced = [
    identity,
    keys,
    intelligence,
    automations,
    customPlugins,
    jobs,
    settings,
  ];
  static const inPeople = [feedback, helpers];

  bool get technical => this == advanced || inAdvanced.contains(this);
  OwnerPlace get onPhone => this == home ? advanced : this;

  static OwnerPlace fromPath(String? value) =>
      values.where((p) => p.path == value || p.name == value).firstOrNull ??
      overview;
}

enum AdminTask {
  invitePeople(OwnerPlace.readers, {'inviteAccount'}),
  seePeople(OwnerPlace.readers, {'adminReaders', 'adminIntelligenceUsage'}),
  allowAi(OwnerPlace.readers, {
    'adminReaderPermissions',
    'changeAdminReaderPermissions',
  }),
  permissions(OwnerPlace.readers, {
    'adminReaderPermissions',
    'changeAdminReaderPermissions',
    'useGroupPermissions',
  }),
  personDevices(OwnerPlace.readers, {
    'adminReaderDevices',
    'adminSignOutReaderDevice',
  }),
  trustedDevices(OwnerPlace.readers, {
    'adminTrustedDevices',
    'adminDistrustDevice',
    'linkAdminAccount',
    'unlinkAdminAccount',
  }),
  personRole(OwnerPlace.readers, {'changeReaderRole'}),
  personSignIn(OwnerPlace.readers, {'unlinkReaderProviderAccount'}),
  messages(OwnerPlace.feedback, {
    'adminFeedback',
    'adminMarkFeedback',
    'postAdminFeedbackIdReply',
  }),
  helpers(OwnerPlace.helpers, {'adminHelpers', 'turnHelpers'}),
  addLibraries(OwnerPlace.libraries, {
    'adminLibraries',
    'adminLibraryAdd',
    'adminLibraryEnable',
    'adminLibraryOrder',
    'adminLibraryRemove',
    'connectKavita',
  }),
  folderLibraries(OwnerPlace.libraries, {
    'adminFolders',
    'folderInbox',
    'folderUpload',
    'folderFile',
    'folderScan',
    'folderEntries',
    'folderCorrect',
  }),
  replaceLibrary(OwnerPlace.libraries, {
    'previewSourceReplacement',
    'activateSourceReplacement',
  }),
  matchCopies(OwnerPlace.libraries, {
    'workMatches',
    'splitWorkCopy',
    'decideDifferentWorks',
    'reverseWorkDecision',
  }),
  lookUpAuthors(OwnerPlace.libraries, {'adminSources', 'adminSourceSwitch'}),
  tidyUp(OwnerPlace.libraries, {
    'adminTidy',
    'adminTidyJoin',
    'adminTidyKeepApart',
    'adminTidyUndo',
  }),
  lending(OwnerPlace.libraries, {'adminSettings', 'updateAdminSettings'}),
  runPlugins(OwnerPlace.plugins, {
    'getAdminPluginFolders',
    'addAdminPluginFolder',
    'removeAdminPluginFolder',
    'lookAdminPluginFolders',
    'getAdminPlugins',
    'adminPluginApprove',
    'adminPluginEnable',
    'adminPluginDisable',
    'adminPluginSettings',
    'deleteAdminPluginsId',
    'getMarketplace',
    'getMarketplaceItem',
    'cancelMarketplaceItem',
    'removeMarketplaceItem',
  }),
  updatePlugins(OwnerPlace.plugins, {
    'getPluginUpdates',
    'setPluginUpdates',
    'updateAllPlugins',
    'updatePlugin',
    'postponePluginUpdate',
    'goBackPluginUpdate',
  }),
  installPlugins(OwnerPlace.customPlugins, {
    'adminInstallPlugin',
    'setPluginDeveloper',
    'pluginRegistriesList',
    'pluginRegistryAdd',
    'pluginRegistryRemove',
    'pluginRegistryListing',
    'pluginRegistryInstall',
  }),
  backUp(OwnerPlace.backups, {
    'serverBackups',
    'serverBackupEffects',
    'startBackupJob',
    'restoreServerBackup',
    'deleteServerBackup',
  }),
  secureAddress(OwnerPlace.address, {'serverAddress', 'chooseServerAddress'}),
  problems(OwnerPlace.problems, {
    'serverDiagnostics',
    'deleteServerDiagnostics',
    'serverDiagnosticsFile',
    'serverProblem',
  }),
  collector(OwnerPlace.advanced, {
    'setTelemetryCollector',
    'removeTelemetryCollector',
  }),
  copyBackups(OwnerPlace.backups, {
    'setBackupStorage',
    'deleteBackupStorage',
    'renewRecoveryKey',
    'confirmRecoveryKey',
    'copyBackupNow',
    'findBackupCopies',
    'restoreBackupCopy',
  }),
  updateServer(OwnerPlace.updates, {
    'serverUpdate',
    'startServerUpdate',
    'goBackServer',
    'chooseAutomaticUpdates',
  }),
  alerts(OwnerPlace.overview, {
    'serverGlance',
    'serverAlerts',
    'snoozeServerAlert',
  }),
  rename(OwnerPlace.overview, {'adminSettings', 'updateAdminSettings'}),
  finishSetup(OwnerPlace.overview, {'setupProgress', 'changeSetup'}),
  companySignIn(OwnerPlace.identity, {
    'adminSignIn',
    'setAdminSignIn',
    'removeAdminSignIn',
    'setGroupPermissions',
  }),
  apiKeys(OwnerPlace.keys, {
    'adminApiKeysList',
    'adminApiKeyCreate',
    'adminApiKeyRevoke',
    'reviewAgentAccess',
    'approveAgentAccess',
    'refuseAgentAccess',
  }),
  aiPrograms(OwnerPlace.intelligence, {
    'adminAgentRuntime',
    'adminSetAgentRecipeRegistry',
    'adminForgetAgentRecipeRegistry',
    'adminSettings',
    'updateAdminSettings',
  }),
  voiceServices(OwnerPlace.intelligence, {
    'getAdminVoice',
    'setAdminVoice',
    'deleteAdminVoice',
    'setAdminVoiceFirst',
    'setAdminOwnerVoice',
    'testAdminVoice',
    'getAdminSpeech',
    'setAdminSpeech',
    'deleteAdminSpeech',
  }),
  preparation(OwnerPlace.automations, {
    'getAdminMetadataJobs',
    'postAdminMetadataJobsIdCancel',
    'postAdminMetadataJobsIdRetry',
  }),
  musicFolders(OwnerPlace.music, {'getAdminMusic', 'setAdminMusicReaders'}),
  watchVideo(OwnerPlace.video, {'getAdminVideo', 'setAdminVideoReaders'}),
  activity(OwnerPlace.jobs, {'adminJobs', 'controlJob'}),
  serverDetails(OwnerPlace.settings, {
    'adminOverview',
    'adminSettings',
    'updateAdminSettings',
  }),
  usualHome(OwnerPlace.advanced, {'adminHome', 'updateAdminHome'});

  const AdminTask(this.place, this.operations);
  final OwnerPlace place;
  final Set<String> operations;
}

const removedFromPhone = {'addAdminHomeDate', 'removeAdminHomeDate'};

const replacedByPlugins = {
  'adminUpdateAgentImage': 'updatePlugin',
  'adminRollBackAgentImage': 'goBackPluginUpdate',
  'adminApproveAgentDownload': 'getMarketplaceItem',
};

enum ServerNeed { setup, library, people }

List<SetupPart> setupLeft(Map<String, dynamic>? progress) =>
    progress == null ||
        progress['dismissed'] == true ||
        progress['finished'] == true
    ? const []
    : [
        for (final part in SetupPart.values)
          if (part != SetupPart.owner &&
              SetupPlan.read(progress, hasAccount: true).of(part) ==
                  PartState.todo)
            part,
      ];

List<ServerNeed> serverNeeds(
  Map<String, dynamic> overview,
  Map<String, dynamic>? progress,
) {
  if (setupLeft(progress).isNotEmpty) return const [ServerNeed.setup];
  final library =
      overview['kavitaOrigin'] != null ||
      (progress?['steps'] as List? ?? const []).any(
        (step) =>
            step is Map && step['id'] == 'library' && step['state'] == 'done',
      );
  return [
    if (!library && progress != null) ServerNeed.library,
    if (library && overview['readers'] == 0) ServerNeed.people,
  ];
}
