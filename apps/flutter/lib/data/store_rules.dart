import 'api/operations.g.dart';

const leftOutOfStores = {
  Operation.getMarketplaceItem,
  Operation.getPluginUpdates,
  Operation.setPluginUpdates,
  Operation.updateAllPlugins,
  Operation.updatePlugin,
  Operation.postponePluginUpdate,
  Operation.goBackPluginUpdate,
  Operation.adminInstallPlugin,
  Operation.adminPluginApprove,
  Operation.setPluginDeveloper,
  Operation.pluginRegistriesList,
  Operation.pluginRegistryAdd,
  Operation.pluginRegistryRemove,
  Operation.pluginRegistryListing,
  Operation.pluginRegistryInstall,
  Operation.adminSetAgentRecipeRegistry,
  Operation.adminForgetAgentRecipeRegistry,
  Operation.adminApproveAgentDownload,
  Operation.adminUpdateAgentImage,
  Operation.adminRollBackAgentImage,
};
