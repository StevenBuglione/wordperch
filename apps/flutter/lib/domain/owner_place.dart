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
  updates('updates'),
  advanced('advanced'),
  automations('automations'),
  customPlugins('custom-plugins');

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
    plugins,
    backups,
    updates,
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
  static const inPeople = [feedback];

  bool get technical => this == advanced || inAdvanced.contains(this);
  OwnerPlace get onPhone => this == home ? advanced : this;

  static OwnerPlace fromPath(String? value) =>
      values.where((p) => p.path == value || p.name == value).firstOrNull ??
      overview;
}

enum AdminTask {
  invitePeople(OwnerPlace.readers, {'inviteReader', 'inviteAccount'}),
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
  personSignIn(OwnerPlace.readers, {
    'setReaderSignInEmail',
    'unlinkReaderProviderAccount',
  }),
  messages(OwnerPlace.feedback, {
    'adminFeedback',
    'adminMarkFeedback',
    'postAdminFeedbackIdReply',
  }),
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
  lending(OwnerPlace.libraries, {'adminSettings', 'updateAdminSettings'}),
  runPlugins(OwnerPlace.plugins, {
    'getAdminPlugins',
    'adminPluginApprove',
    'adminPluginEnable',
    'adminPluginDisable',
    'adminPluginSettings',
    'deleteAdminPluginsId',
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
  backUp(OwnerPlace.backups, {'adminJobs', 'startBackupJob'}),
  serverVersion(OwnerPlace.updates, {'adminOverview'}),
  rename(OwnerPlace.overview, {'adminSettings', 'updateAdminSettings'}),
  finishSetup(OwnerPlace.overview, {'setupProgress'}),
  companySignIn(OwnerPlace.identity, {
    'adminSignIn',
    'setAdminSignIn',
    'removeAdminSignIn',
    'setPasswordSignIn',
    'setGroupPermissions',
  }),
  apiKeys(OwnerPlace.keys, {
    'adminApiKeysList',
    'adminApiKeyCreate',
    'adminApiKeyRevoke',
  }),
  aiPrograms(OwnerPlace.intelligence, {
    'adminAgentRuntime',
    'adminUpdateAgentImage',
    'adminRollBackAgentImage',
    'adminSetAgentRecipeRegistry',
    'adminForgetAgentRecipeRegistry',
    'adminApproveAgentDownload',
    'adminSettings',
    'updateAdminSettings',
  }),
  voiceServices(OwnerPlace.intelligence, {
    'getAdminVoice',
    'setAdminVoice',
    'deleteAdminVoice',
    'setAdminVoiceFirst',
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

List<String> librariesAway(Map<String, dynamic> page) => [
  for (final library in page['libraries'] as List? ?? const [])
    if (library is Map && library['state'] == 'unavailable')
      library['name'] as String? ?? '',
];

enum ServerAlert { setup, library, away, disk, plugins, people }

List<ServerAlert> serverAlerts(
  Map<String, dynamic> overview, {
  bool setupLeft = false,
  Iterable<String> away = const [],
}) {
  final health = overview['health'];
  final disk = health is Map ? health['diskPercent'] : null;
  final connected = overview['kavitaOrigin'] != null;
  final waiting = overview['pluginsWaiting'];
  return [
    if (setupLeft) ServerAlert.setup,
    if (!connected && !setupLeft) ServerAlert.library,
    if (away.isNotEmpty) ServerAlert.away,
    if (disk is int && disk >= 90) ServerAlert.disk,
    if (waiting is int && waiting > 0) ServerAlert.plugins,
    if (connected && !setupLeft && overview['readers'] == 0) ServerAlert.people,
  ];
}
