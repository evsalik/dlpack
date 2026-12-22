// ##################################################################################################
// #                                                                                                #
// #                                                                                                #
// #        .-'                                                        '-.                          #
// #       /         _.-""""""""""-._            _.-""""""""""-._         \                         #
// #      /        .'                '.        .'                '.        \              )         #
// #     |         |       .--.       |        |       .--.       |         |            (          #
// #     |         |      ( () )      |  ,-.   |      ( () )      |         |             )         #
// #     |         |       '--'       | ( /    |       '--'       |         |              (   (    #
// #      \        '.                .'  ) )   '.                .'        /              )     )   #
// #       \            '-.____.-'      (_/         '-.____.-'            /              (     (    #
// #        \                                                            /                )         #
// #         '.               '.                        .'  ____________________________   *        #
// #           '-.              '-.________________.-'[#####]__________________________|@@@    -    #
// #              '-._                                       '---------------------------' *        #
// #                  '-.__                                __.-'                                    #
// #                                                                                                #
// #                                                                                                #
// #                                    >>>   b i g e g o   <<<                                     #
// #                                    >>>   s h i n t t   <<<                                     #
// #                                 >>>   c o n g r a c i a   <<<                                  #
// #                                                                                                #
// ##################################################################################################
"GameInfo"
{
    game        "citadel"
    title       "Citadel"
    type        multiplayer_only
    nomodels 1
    nohimodel 1
    nocrosshair 0
    hidden_maps
    {
        "test_speakers"         1
        "test_hardware"         1
    }
    nodegraph 0
    perfwizard 0
    tonemapping 0 
    GameData    "citadel.fgd"
    
    PGIVersion "48C04ECAFC6448F8D3F41F0AA3A15D065501751CF45FBE32DF6CB951BC4F7F6E"   // VALVE (28): Valve's gameinfo version stamp; the installer keeps the one in the player's own gameinfo.gi
    
    Localize
    {
        DuplicateTokensAssert   1
    }
    
    // VALVE (28): Valve's list of game languages, as in Valve's own gameinfo.gi
    SupportedLanguages
    {
        "brazilian" "3"
        "czech" "3"
        "english" "3"
        "french" "3"
        "german" "3"
        "italian" "3"
        "indonesian" "3"
        "japanese" "3"
        "koreana" "3"
        "latam" "3"
        "polish" "3"
        "russian" "3"
        "schinese" "3"
        "spanish" "3"
        "thai" "3"
        "turkish" "3"
        "ukrainian" "3"
    }
    
    FileSystem
    {   
        SearchPaths
        {  
            addonroot	citadel/deadworks_addons
            Game_UILanguage     citadel_*LANGUAGE*   // VALVE (24.1): Valve renamed Game_Language to Game_UILanguage (localized UI images)
            Game                citadel/addons
            Mod                 citadel
            Write               citadel          
            Game_LowViolence    citadel_lv   // VALVE (28): low-violence files, only mounted in low-violence mode (after addons, so the mods still load)
            Game                citadel
            Mod                 core
            Write               core
            Game                core        
        }

        "UserSettingsPathID"        "USRLOCAL"
        "LegacyUserSettingsPathID"  "MOD"
    }
    
    MaterialSystem2
    {
        RenderModes
        {
            game Default
            game Forward
            game Deferred
            game Outline
            game Depth
            game FrontDepth
            game ShadowSilhouette

            dev ToolsVis
            dev ToolsWireframe
            tools ToolsUtil
        }
    }

    MaterialEditor
    {
        "DefaultShader" "environment_texture_set"
    }

    NetworkSystem
    {
        BetaUniverse
        {
            FakeLag         0
            FakeLoss        0
            UseSerializedEntityPool 1
            FakeReorderPct 0
            FakeReorderDelay 0
            FakeJitter "off"
        }

        "SkipRedundantChangeCallbacks"  "1"
    }

    RenderSystem
    {
        IndexBufferPoolSizeMB 32
        UseReverseDepth 1
        Use32BitDepthBuffer 0
        Use32BitDepthBufferWithoutStencil 0
        SwapChainSampleableDepth 1
        VulkanMutableSwapchain 1
        "LowLatency"                                "1"   // CUSTOM (Nov 20): Reflex on. 0 = off, 1 = on. [def: "1"]
        "VulkanRequireSubgroupWaveOpSupport"        "1"
        "VulkanRequireDescriptorIndexing"           "1"
        "VulkanSteamShaderCache" "1"
        "VulkanSteamAppShaderCache" "1"
        "VulkanSteamDownloadedShaderCache" "1"
        "VulkanAdditionalShaderCache" "vulkan_shader_cache.foz"
        "VulkanStagingPMBSizeLimitMB" "384"
        "GraphicsPipelineLibrary"   "1"
        "VulkanOnlyTestProbability" "0"
        "VulkanDefrag"              "1"
        "MinStreamingPoolSizeMB"    "1024"
        "MinStreamingPoolSizeMBTools" "2048"
    }

    NVNGX
    {
        AppID 103371621
        SupportsDLSS 1
	ReflexLateWarp 1 // PIDJAN (17 Dec): was 0
    }

    Engine2
    {
        HasModAppSystems 1
        Capable64Bit 1
        URLName citadel
        RenderingPipeline
        {
            SupportsMSAA 0
            DistanceField 1 // PIDJAN (17 Dec): was 0
            AmbientOcclusionProxies 0
        }
	PauseSinglePlayerOnGameOverlay 1
	PauseOnCtrlConsole 0 
	DefensiveConCommands 1
	DisableLoadingPlaque 1
	LocalServerClientAccess 1
	MapMaxCoord 32768
    }

    ContentBuilder
    {
        ResourceCompilerDirectXUsesWARP "0"
    }

    SoundSystem
    {
        SteamAudioEnabled            "1"
        WaveDataCacheSizeMB          "256"
        "UsePlatTime"            "1"
    }
    Sounds
    {
        HierarchicalEncodingFiles    "1"
    }

    ToolsEnvironment
    {
        "Engine"    "Source 2"
        "ToolsDir"  "../sdktools"
    }
    
    pulse
    {
        "pulse_enabled"                 "1"
    }

    Hammer
    {
        "fgd"                   "citadel.fgd"
        "GameFeatureSet"        "Citadel"
        "DefaultSolidEntity"    "trigger_multiple"
        "DefaultPointEntity"    "info_player_start"
        "NavMarkupEntity"       "func_nav_markup"
        "OverlayBoxSize"            "8"
        "TileMeshesEnabled"         "1"
        "RenderMode"                "ToolsVis"
        "CreateRenderClusters"      "1"
        "DefaultMinDrawVolumeSize"  "2048"
        "DefaultMinTrianglesPerCluster" "16384"
        "TileGridSupportsBlendHeight"   "1"
        "TileGridBlendDefaultColor" "0 255 0"
        "LoadScriptEntities" "0"
        "UsesBakedLighting" "1"
        "UseAnalyticGrid" "0"
        "SupportsDisplacementMapping" "0"
        "SteamAudioEnabled"             "1"
        "LatticeDeformerEnabled"        "1"
        "ShadowAtlasWidth" "0"
        "ShadowAtlasHeight" "0"
        "TimeSlicedShadowMapRendering" "1"
    }

    SoundTool
    {
        "DefaultSoundEventType" "src1_3d"

        SoundEventBaseOptions
        {
            "Base.Announcer.VO.2d" ""
            "Base.World.VO.Emitter.3d" ""
            "Base.Hero.VO.Ping.2d" ""
            "Base.Hero.VO.2d" ""
            "Base.Hero.VO.3d" ""
            "Base.Hero.VO.Ability.3d" ""
            "Base.Hero.VO.Ultimate.3d" ""
            "Base.Hero.VO.Dash.3d" ""
            "Base.Hero.VO.Effort.3d" ""
            "Base.Hero.VO.Pain.3d" ""
            "Base.Hero.VO.Melee.3d" ""
            "Base.Hero.VO.Death.3d" ""
        }
    }

    RenderPipelineAliases
    {
    }

    ResourceCompiler
    {
	ForceVulkanForMapBuild 1
        DefaultMapBuilders
        {
            "bakedlighting" "1"
            "envmap"    "0"
            "nav"       "1"
            "sareverb" "0"
            "sapaths" "0"
            "sacustomdata" "1"
        }
	GameSpecificPostMapBuildSteps
	{
		"pve_nav_cache"	"1"	// Bake the spots the PVE directors spawn things on
	}
// bigego + shintt

        MeshCompiler
        {
            OptimizeForMeshlets 1
            TrianglesPerMeshlet 64
            UseMikkTSpace 1
            EncodeVertexBuffer 1
            EncodeVertexBufferVersion 1
            EncodeVertexBufferLevel 3
            EncodeIndexBuffer 1
            SplitDepthStream 1
        }

        WorldRendererBuilder
        {
            VisibilityGuidedMeshClustering      "1"
            MinimumTrianglesPerClusteredMesh    "8192"
            MinimumVerticesPerClusteredMesh     "8192"
            MinimumVolumePerClusteredMesh       "8192"
            MaxPrecomputedVisClusterMembership  "96"
            MaxCullingBoundsGroups              "128"
            UseAggregateInstances               "1"
            AggregateInstancingMeshlets         "1"
            BakePropsWithExtraVertexStreams     "1"
            MergeTranslucents					"1"
            BakePrecomputedShadows				"1"
            BakePrecomputedShadowsForDirectionalLights "0"
            BakePrecomputedDepthPyramids		"0"
            PrecomputedShadowmapAtlas			"1" // so precomputed shadows work without bindless (dx11)
            PrecomputedShadowmapAtlasBorder		"1"
            PrecomputedShadowmapResolutionDefault "0" // should match SceneSystem/FogCachedShadowTileSizeTools

        }

        BakedLighting
        {
            Version 5
            ImportanceVolumeTransitionRegion 512
            LightmapChannels
            {
                direct_light_shadows 1
                debug_chart_color 1
                directional_irradiance_sh2_dc 1
                
                directional_irradiance_sh2_lum
                {
                    CompressedFormat DXT1
                }
            }
            LightmapGutterSize 2
            UseStaticLightProbes 0
            LPVAtlas 1
            BC6HHueShiftFixup 0
            Repack2 1
        }

        SteamAudio
        {
            ReverbDefaults
			{
				GridGenerationType	"0"
				FilterUsingVolumes	"1"
				FilterUsingNavMesh	"0"
				GridSpacing			"3.0"
				HeightAboveFloor	"1.5"
				RebakeOption		"0"
				NumRays				"32768"
				NumBounces			"64"
				IRDuration			"1.0"
				AmbisonicsOrder		"1"
				ClusteringEnabled	"0"
				ClusteringCubemapResolution	"16.0"
				ClusteringDepthThreshold	"10.0"
			}
			PathingDefaults
			{
				GridGenerationType	"0"
				FilterUsingVolumes	"1"
				FilterUsingNavMesh	"0"
				GridSpacing			"3.0"
				HeightAboveFloor	"1.5"
				RebakeOption		"0"
				NumVisSamples		"1"
				ProbeVisRadius		"0"
				ProbeVisThreshold	"0.1"
				ProbeVisPathRange	"1000.0"
			}
			CustomDataDefaults
			{
				GridGenerationType	"0"
				FilterUsingVolumes	"1"
				FilterUsingNavMesh	"1"
				GridSpacing		"6"
				HeightAboveFloor	"1.5"
				RebakeOption		"0"
				BakeOcclusion		"0"
				BakeDimensions		"1"
				BakeMaterials		"0"
				OcclusionPathing			"1"
				OcclusionReflection			"0"
				OcclusionReflectionRays		"16384"
				OcclusionReflectionBounces	"16"
				DimensionsOutsideThreshold	"0.02"

			}
			ProbeGenerationVolumeDefaults
			{
				Spacing			"3.0"
				Height			"1.5"
				HeightSpacing		"12"
				UseForReverb		"0"
				UseForPathing		"0"
				UseForCustomData	"1"
				FilterUsingVolumes	"1"
				FilterUsingNavMesh	"1"
			}
		}
		SoundEventScripts
		{
			OmitMetadataAndLineText "1"
		}
        SoundStackScripts
        {
            CompileStacksStrict "1"
        }
        VisBuilder
        {
            MaxVisClusters "4096"
            PreMergeOpenSpaceDistanceThreshold "128.0"
            PreMergeOpenSpaceMaxDimension "2048.0"
            PreMergeOpenSpaceMaxRatio "8.0"
            PreMergeSmallRegionsSizeThreshold "20.0"
        }

        VDataLocalization
		{
			GameOutputPath	"resource/localization/citadel_vdata"
			TokenPrefix		"Citadel_VData_"
		}

		TextureCompiler
		{
			//Compressor              "lz4"
			//CompressMipsOnDisk      "1"
			//CompressMinRatio        "95"
			AllowNP2Textures		"1"
			AllowPanoramaMipGeneration	"1"
			//PublicToolsDefaultMaxRes "2048"
		}

    }

    Source1Import
    {
        "forcevtxfileupconvert" 1
    }

    WorldRenderer
    {
        EnvironmentMaps                 1
        EnvironmentMapFaceSize          256
        EnvironmentMapRenderSize        1024
        EnvironmentMapFormat            BC6H
        EnvironmentMapPreviewFormat     BC6H
        EnvironmentMapColorSpace        linear
        EnvironmentMapMipProcessor      GGXCubeMapBlur
        "EnvironmentMapUseCubeArray"    1
        "EnvironmentMapCacheSizeTools"  300
        BindlessSceneObjectDesc         CitadelBindlessDesc
        GrassCastsShadows               0
	DirectLightBaking 0
	LPVEdgeBlending 0
    }

    SceneSystem
	{
	  CharacterDecals 0
		GpuLightBinner 1
		GpuLightBinnerBinEnvMaps 1
		GpuLightBinnerBinLPVs 1
		HDRFrameBuffer 0
		PointLightShadowsEnabled 0
		PunctualContactShadows 0

		FogCachedShadowAtlasHeight 0
		FogCachedShadowAtlasWidth 0
		FogCachedShadowTileSize 0
		FogCachedShadowAtlasWidthTools 0
		FogCachedShadowAtlasHeightTools 0
		FogCachedShadowTileSizeTools 0 // should match WorldRendererBuilder/PrecomputedShadowmapResolutionDefault
		GpuLightBinnerSunLightFastPath 1
		CSMCascadeResolution 0
		SunLightManagerCount 0
		SunLightManagerCountTools 0
		DefaultShadowTextureWidth 0
		DefaultShadowTextureHeight 0
		DynamicShadowResolution 0
		DisableShadowFullSort 0


		TransformTextureRowCount	1024
		TransformTextureRowCountToolsMode 6144
		SunLightMaxCascadeSize		0
		SunLightShadowRenderMode	Depth
		NonTexturedGradientFog		0
		CubemapFog 0
		VolumetricFog 0
		FrameBufferCopyFormat R11G11B10F
		Tonemapping 0

		WellKnownLightCookies
		{
			"blank" "materials/effects/lightcookies/blank.vtex"
			"flashlight" "materials/effects/lightcookies/flashlight.vtex"
		}

		ComputeShaderSkinning 1
	}


    NavSystem
    {
        "NavTileSize" "128.0"
        "NavCellSize" "1.5"
        "NavCellHeight" "2.0"
        "NavHullsPreset" "default"
        "NavRegionMinSize" "8"
        "NavRegionMergeSize" "20"
        "NavEdgeMaxLen" "1200"
        "NavEdgeMaxError" "51.0"
        "NavVertsPerPoly" "4"
        "NavDetailSampleDistance" "120.0"
        "NavDetailSampleMaxError" "2.0"
        "NavSmallAreaOnEdgeRemovalSize" "81.0"
    }

    AnimationSystem
    {
        "DisableServerInterpCompensation"   "1"
        "DisableAnimationScript"    "1"
        "ServerPoseRecipeHistorySize"   "60"
        "ClientPoseRecipeHistorySize"   "60"
    }

    ModelDoc
    {
        "models_gamedata"           "models_gamedata.fgd"
        "features"                  "animgraph;modelconfig;gamepreview;wireframe_backfaces;distancefield"
    }

    Particles
    {
        "EnableParticleShaderFeatureBranching"  "1"
        "Float16HDRBackBuffer" "1"
        "PET_SupportFadingOpaqueModels" "1"
        "Features" "non_homogenous_forward_layer_only"
	"BindlessParticleShader" "1"
	GPUParticles 1
	"EnableMixedResolution" "1"   // SQOOKY (24.1): particles drawn at lower resolution (GPU, big fights)
	MixedResolution                // SQOOKY (24.1)
	{
		"Slices" "16"
	}
	"PerVertexLighting" "0"       // SQOOKY (24.1)
	"PostSimulate" "0"            // SQOOKY (24.1)
    }

	Physics
	{
		"EnableWorldCompounds"			"1"
	}

    ConVars
    {   

// characters dark in portraits (end screen and shop) → lb_enable_dynamic_lights = true
// can't see heroes in shop and end screen → comment out citadel_portrait_world_renderer_off or set it to false
// Sinners lights look like triangles → comment out sc_screen_size_lod_scale_override or increase the value
// holes in victor and paige and paradox etc at certain angles → comment out sc_screen_size_lod_scale_override or increase the value
// buildings pop in and out → comment out r_farz or r_mapextents or increase the value

// bigego + shintt + congracia

thread_pool_option "4" 		// CUSTOM (bigego: 0). bigego's note: 0 for intel 12th 13th 14th | 4 for amd
r_aspectratio "2.4"              // CUSTOM: FOV (bigego leaves it unset = Valve's FOV)
r_farz "6000"
r_mapextents "3500"
fps_max "0"

// ============================================================
// ============================================================
// 01. THREADS / PARALLELISM / ENGINE
// ============================================================
engine_max_ticks_to_simulate "2"
engine_allow_multiple_simulates_per_frame "true"
engine_no_focus_sleep "0"
engine_low_latency_sleep_after_client_tick "true"
engine_accurate_input_processing_delta_time "true"
enable_priority_boost "true"
cl_batch_entity_list_ops_during_latch true
cl_interp_parallel 1
r_add_views_in_pre_output 1
r_threaded_particles "1"
r_threaded_scene_object_update "1"
r_threaded_particle_creation "1"
cl_bone_cache_optimization "1"
sc_cache_envmap_lpv_lookup "false"
phys_multithreading_enabled "1"
animgraph2_enable_parallel_update "1"
parallel_perform_invalidate_physics "1"
nav_obstruction_async_update "true"
parallel_update_surrounding_bounds_in_spatial_partition_update "1"
cl_pred_optimize "true"
cl_pred_parallel_postnetwork "true"
cl_skip_hierarchy_update_for_unchanged_entities "true"
cl_generate_postdataupdatepreserved "false"   // CUSTOM (CompLock): skip update callbacks for unchanged entities in view (CPU)
cl_parallel_readpacketentities "1"
cl_parallel_readpacketentities_threshold "2"
cl_modifier_parallel_gather_status_effect_updates "true"
sv_parallel_packentities "2"
sv_parallel_checktransmit "2"
sv_parallel_sendsnapshot "2"
iv_parallel_latch "1"
iv_wrapped_parallel_latch "1"
iv_parallel_restore "1"
nav_pathfind_multithread "1"
fs_async_threads "-1"
save_parallel "true"
 
// ============================================================
// 02. NETWORK / NETCODE / PREDICTION
// ============================================================
net_gather_child_fields_only "1"
tv_enable_delta_frames "false"
cl_predictioncopy_runs "0"
cl_predict "1"
cl_predictweapons "1"
cl_lagcompensation "1"
cl_interp "0"
cl_interp_ratio "0"
cl_updaterate "128"
cl_cmdrate "128"
cl_maxpackets "128"
cl_resend "2"
cl_resendinterval "2"
cl_resendtimeout "2"
cl_smooth "0"
cl_smoothtime "0.01"
cl_smooth_draw_debug "0"
cl_clock_buffer_ticks "1"
cl_prediction_savedata_postentitypacketreceived "1"
net_async_clientconnect "1"
net_maxcleartime "0.005"
net_maxroutable "1200"
net_splitpacket_maxrate "30000"
cl_tickpacket_recvmargin_desired "5"
cl_tickpacket_desired_queuelength "1"
cl_poll_network_early "0"
cl_usesocketsforloopback "1"
rate "786432"
sv_minrate "133120" // VALVE (build 6863): floor raised from 98304
sv_maxunlag "0.500"
sv_maxunlag_player "0.200"
sv_lagcomp_filterbyviewangle "false"
sv_maxupdaterate "40"
sv_minupdaterate "10"
sv_enable_donttransmit "1"
sv_pvs_max_distance "2500"
sv_remove_ent_from_pvs "1"
sv_hide_ent_in_pvs "1"
sv_force_transmit_players "1"
sv_cloth_interp_rot "0"
sv_stepsize "18"
sv_waterdist "0"
sv_frame_perf_sample_buffer_max "100"
sv_debug_overlays_bandwidth "65536"
cq_enable "true"
cq_buffer_bloat_msecs_max "120"
 
// ============================================================
// 03. GENERAL QUALITY / PRESETS / FPS / RENDER
// ============================================================
fps_max_ui "120"
gpu_level "1"
cpu_level "1"
gpu_mem_level "0"
mat_set_shader_quality "0"
r_citadel_shader_quality "0"     // SQOOKY (26.6, OptimizationLock 4.2): Valve re-added it (default 2 = high: area lights, cubemaps on rough surfaces)
mat_async_shader_load "1"
mat_viewportscale "1"            // CUSTOM (bigego: 0.6): full resolution
frame_sync_enabled "0"
citadel_video_preset "9"
r_force_zprepass "0"
r_frame_sync_enable "1"
r_low_latency "1" // CUSTOM (Nov 20): Reflex on (the menu / video.txt setting is what applies)
r_vma_defrag_algorithm "0"
r_vma_defrag_enabled "1"
r_skip_precache_validation_check "true"
r_update_particles_on_render_only_frames "true"
r_renderdoc_auto_shader_pdbs "false"
r_async_compute_fog "true"
r_async_shader_compile_notify_frequency "999"
r_suppress_redundant_state_changes "1"
r_use_memory_budget_model "true"
r_allow_low_gpu_memory_mode "1"
r_experimental_lag_limiter "0"
r_vulkan_sw_cmd_lists "1"
r_dx11_software_cmd_lists "1"
r_flush_on_pooled_ib_resize "false"
r_pipeline_stats_present_flush "0"
r_pipeline_stats_command_flush "0"
r_pipeline_stats_use_flush_api "0"
r_cache_pool_allocations "1"
r_max_portal_render_targets "2"
r_dashboard_render_quality "0"
r_citadel_render_game "1"
r_citadel_antialiasing "0"
r_citadel_fsr2_sharpness "0"
r_citadel_fsr_enable_mip_bias "false"
r_citadel_fsr_rcas_sharpness "0"
r_fullscreen_gamma "2.2"
r_nearz "15"
r_colorblindsim_rendermethod 0
rtx_dynamic_blas "false"
rtx_dynamic_blas_caching "true"
rtx_force_default_hitgroup "true"
rtx_texture_resolution "64"
stats_collect_gpu "0"
battery_saver "0"
 
// ============================================================
// 04. LIGHTING / SSAO / AMBIENT
// ============================================================
r_directlighting "0"
r_indirectlighting "1"
r_multiscattering "0"
r_rendersun "0"
r_force_ambient "2"
r_ambientmin "0.35"
r_ambientfactor "12"
r_ambientboost "1"
r_ssao "0"
r_ssao_strength "0"
r_ssao_blur "0"
r_citadel_ssao_quality "0"
r_citadel_ssao_thin_occluder_compensation "0"
r_citadel_ssao_denoise_passes "0"
r_citadel_ssao_radius "0"
lb_enable_sunlight "0"
lb_enable_lights "0"
lb_enable_dynamic_lights "0"
lb_enable_stationary_lights "0"
lb_ssss_samples "0"
lb_max_visible_barn_lights_override "1"
lb_max_visible_envmaps_override "4"
lb_cubemap_normalization_max "1"
lb_cubemap_normalization_roughness_begin "0.01"
lb_bin_slices "0"
lb_enable_newsum "false"
lb_barnlight_shadow_use_precomputed_vis "0"
vis_enable "1"
vis_sunlight_enable "0"
sc_disable_spotlight_shadows "1"
sc_disable_baked_lighting "false"
sc_hdr_enabled_override "0"
sc_barnlight_enable_precomputed_vis "1"
r_directional_lightmaps "false"
r_lightmap_size "4"
r_lightmap_size_directional_irradiance "4"
r_lightmap_bicubic_filtering "1"
r_light_flickering_enabled "false"
r_light_sensitivity_mode "false"  // CUSTOM (bigego: true): headshot flash on models is back (pak08 keeps body hits flash-free)
r_environment_map_roughness_range "0.01"
r_cubemap_normalization "1"
r_cubemap_debug_colors "0"
r_arealights "false"
r_aoproxy_default_ambient_strength "0"
r_aoproxy_cull_dist "0.01"
r_aoproxy_min_dist "9999"
r_aoproxy_min_dist_box "9999"
cl_retire_low_priority_lights "1"
mat_colcorrection_disableentities "0"
mat_global_lighting_boost "1"
mat_max_lighting_complexity "1"
mat_tonemapping_occlusion_use_stencil "0"
mat_tonemap_bloom_scale "0"
mat_tonemap_boost "1.15"
mat_colorcorrection "1"
r_lighting_only "0"
r_citadel_disable_npr_lighting "1"
 
// ============================================================
// 05. SHADOWS (general, CSM, LB, sparse shadow tree, distance field)
// ============================================================
r_shadows "0"
r_citadel_shadow_quality "0"
r_citadel_shadowdb "8"
r_citadel_shadow_caching "0"
r_citadel_sun_shadow_slope_scale_depth_bias "1.2"
r_citadel_gpu_culling_shadows "1"
r_citadel_distancefield_shadows "0"
r_citadel_distancefield_farfield_enable "false"
r_citadel_distancefield_blur "false"
r_citadel_distancefield_down_sample "6"
r_citadel_distancefield_occlusion_length "0"
r_citadel_distancefield_ray_origin_bias_max "0"
r_citadel_distancefield_ray_origin_bias_min "0"
r_citadel_distancefield_max_distance "0"
r_distancefield_enable "0"
r_citadel_gpu_preview_baked_shadows "0"
r_citadel_gpu_preview_denoise "0"
r_citadel_gpu_preview_denoise_shadow_passes "0"
r_citadel_gpu_preview_denoise_passes "0"
r_size_cull_threshold_shadow "100"
r_mixed_shadows_fade_out_time "0.0001"
r_shadowtile_waveops "0"
r_showsunshadowdebugrendertargets "0"
r_showsunshadowdebugsplitvis "0"
cl_globallight_shadow_mode "0"
mat_depthbias_shadowmap "0.000001"
mat_slopescaledepthbias_shadowmap "1"
lb_enable_shadow_casting "0"
lb_enable_baked_shadows "0"
lb_barnlight_shadowmap_scale "0.01"
lb_csm_cascade_size_override "0.25"
lb_csm_draw_alpha_tested "0"
lb_csm_draw_translucent "0"
lb_csm_override_staticgeo_cascades "0"
lb_csm_override_staticgeo_cascades_value "0"
lb_csm_cross_fade_override "0"
lb_csm_distance_fade_override "0"
lb_cull_onscreen_bounce_light_shadows "1"
lb_cull_offscreen_bounce_light_shadows "true"
lb_precomputed_shadowmap_enable "0"
lb_precomputed_shadowmap_depth_bias "1"
lb_shadow_map_culling "1"
lb_shadow_texture_height_override "8"
lb_shadow_texture_width_override "8"
lb_timesliced_shadows_dynamic_size "0"
lb_dynamic_shadow_resolution "0"
lb_dynamic_shadow_resolution_base "8"
lb_dynamic_shadow_resolution_quantization "8"
lb_dynamic_shadow_resolution_base_cmp_shadowmapsize "true"
lb_dynamic_shadow_penumbra "0"
lb_mixed_shadows "false"
lb_enable_fog_mixed_shadows "0"
lb_allow_time_sliced_shadow_map_rendering "false"
lb_shadow_map_cull_empty_mixed "true"
lb_csm_receiver_plane_depth_bias "0.00002"
lb_csm_receiver_plane_depth_bias_transmissive_backface "0.0002"
lb_sun_csm_size_cull_threshold_texels "30"
lb_csm_override_bulb_radius "0"
lb_csm_override_staticgeo_cascades_animated_verts "false"
csm_bias_override_0 "1"
csm_bias_override_1 "1"
csm_bias_override_2 "1"
csm_bias_override_3 "1"
csm_cascade_viewdir_shadow_bias_scale "0.1"
csm_cascade0_override_dist "0"
csm_cascade1_override_dist "0"
csm_cascade2_override_dist "0"
csm_cascade3_override_dist "0"
csm_max_dist_between_caster_and_receiver "0"
csm_max_num_cascades_override "0"
csm_max_shadow_dist_override "0"
csm_max_visible_dist "0"
csm_res_override_0 "1"
csm_res_override_1 "1"
csm_res_override_2 "1"
csm_res_override_3 "1"
csm_viewmodel_shadows "false"
csm_viewmodel_farz "1"
csm_viewmodel_max_shadow_dist "1"
csm_viewmodel_max_visible_dist "1"
csm_viewmodel_nearz "512"
csm_sst_max_visible_dist "10"
csm_sst_pushback_distance "100"
csm_sst_shadow_focus_region_caster_headroom "8"
csm_sst_shadow_focus_region_maxz "-1000"
csm_sst_shadow_focus_region_minz "-2000"
csm_sst_vertical_depth_shear_enable "false"
sparseshadowtree_cs_exclude_next_cascade_region "1"
sparseshadowtree_enable_rendering "0"
sparseshadowtree_disable_for_viewmodel "0"
sparseshadowtree_disable_add_layers "1"
sparseshadowtree_parallel_generation "true"
sparseshadowtree_leaf_precision_viewmodel "0"
sc_disable_shadow_fastpath "0"
sc_mesh_shadows_batch_across_materials "false"
sc_shadow_slopescale_depth_bias "0"
sc_shadow_depth_bias_state_override "true"
sc_shadow_depth_bias "0"
 
// ============================================================
// 06. PARTICLES / EFFECTS
// ============================================================
r_drawparticles "1"
r_particle_cables_render "true"
r_particle_cables_render_meshlets "false"
r_particle_cables_cast_shadows "0"
r_particle_cables_culling "1"
cl_particle_max_count "800"
cl_particle_batch_mode "1"
cl_particle_fallback_base "10"
cl_particle_fallback_multiplier "40"
cl_particle_sim_fallback_base_multiplier "40"
cl_particle_sim_fallback_threshold_ms "0.001"
cl_particle_newinit "true"
cl_aggregate_particles "true"
cl_max_particle_pvs_aabb_edge_length "100"
particle_cluster_nodraw "1"
particle_cluster_use_collision_hulls "0"
r_particle_max_draw_distance "300000"
r_particle_max_size_cull "800"
r_particle_max_detail_level "0"
r_particle_max_texture_layers "4"
r_particle_model_per_thread_count "64"
r_particle_model_new "false"
r_particle_model_new8 "false"
r_particle_enable_fastpath "1"
r_particle_gpu_implicit "1"
r_particle_mixed_resolution_viewstart "800"
r_particle_skip_postsim "true"
r_particle_allowprerender "false"
r_particle_batch_collections "true"
r_particle_fixedrandomseeds "true"
r_particle_explicit_fetch "false"
r_particle_newinput "true"
r_particle_timescale "1.1"
r_physics_particle_op_spawn_scale "0"
r_draw_particle_children_with_parents "0"
r_late_particle_job_sync "true"
r_limit_particle_job_duration "true"
r_citadel_screenspace_particles_full_res "true"
r_citadel_disable_particle_lights "true"
r_citadel_mboit_enabled "0"
r_muzzleflashbrightness "0.01"
r_drawtracers "0"
r_drawtracers_firstperson "false"
r_impacts_alt_orientation "0"
r_impacts_decal_grazing_incidence_cutoff "0.0001"
r_impacts_decal_grazing_incidence_variance "0.0001"
cl_impacteffects "0"
cl_show_splashes "0"
cl_glow_brightness "0"
fx_drawmetalspark "false"
shake_show "false"
bullet_tracer_path_debug "0"
 
// ============================================================
// 07. LOD / CULLING / GEOMETRY / PROPS
// ============================================================
r_size_cull_threshold "1.6"
r_size_cull_threshold_fade "0"
r_propsmaxdist "600"
r_lod "-5"
r_fastzreject "1"
r_translucent "true"
r_opaque "1"
r_draw_instances "1"
r_dopixelvisibility "true"
r_pixelvisibility_partial "false"
r_pixelvisibility_spew "0"
r_drawpixelvisibility "0"
r_drawblankworld "0"
r_always_render_all_windows "0"
r_allow_onesweep_gpusort "1"
r_strip_invisible_during_sceneobject_update "1"
r_citadel_gpu_culling "true"
r_citadel_gpu_culling_two_pass "1"
r_citadel_depth_prepass_cull_threshold "60"
r_citadel_depth_prepass_dynamic_objects "false"
sc_screen_size_lod_scale_override "0.00001"
sc_fade_distance_scale_override "150"
sc_instanced_mesh_lod_bias "15"
sc_instanced_mesh_lod_bias_shadow "0.10"
sc_instanced_mesh_size_cull_bias "10"
sc_instanced_mesh_size_cull_bias_shadow "10"
sc_instanced_mesh_motion_vectors "0"
sc_instanced_mesh_mesh_shader "false"
sc_instanced_mesh_enable "false"
sc_instanced_mesh_gpu_culling "true"
sc_instanced_mesh_gpu_density_culling "false"
sc_instanced_mesh_opaque_fade "false"
sc_aggregate_render_mesh_shader "false"
sc_aggregate_rtproxy_instanced_geo "false"
sc_aggregate_rtproxy_unique_geo "false"
sc_aggregate_bvh_threshold "128"
sc_aggregate_gpu_vis_culling "true"
sc_aggregate_gpu_occlusion_culling "1"
sc_aggregate_gpu_culling "true"
sc_mesh_gpu_volume_culling "true"
sc_mesh_gpu_occlusion_culling "true"
sc_mesh_backface_culling "1"
sc_allow_dithered_lod "false"
sc_dithered_lod_transition_amt "0"
sc_allow_dynamic_constant_batching "1"
sc_allow_precomputed_vismembers "1"
sc_disable_culling_boxes "1"
sc_force_single_display_list_per_layer "1"
sc_layer_batch_threshold "128"
sc_layer_batch_threshold_fullsort "20" // PIDJAN (17 Dec): was 80 (CompLock, Nov 18); 20 is the value in Valve's gameinfo and bigego's
sc_enable_discard "true"
sc_force_materials_batchable "true"
sc_clutter_enable "false"
sc_clutter_density_none_size "1"
sc_clutter_density_full_size "0.5"
sc_max_framebuffer_copies_per_layer "0"
mat_shading_complexity_max_instruction_count "1"
mat_shading_complexity_max_register_count "1"
skeleton_instance_lod_optimization "1"
update_all_keyframed_in_spatial_partition_update "0"
always_perform_full_spatial_partition_update "1"
mesh_calculate_curvature_smooth_pass_count "0"
cl_entityiter_allow_world_occlusion "0"
cl_simulate_dormant_entities "false"
citadel_zipline_render_mode "0"
 
// ============================================================
// 08. TEXTURES
// ============================================================
r_texture_load_async "1"
r_texture_stream_mip_bias "1"
r_texture_pool_size "256"
r_texture_lod_scale "8"
r_texture_stream_resolution_bias "0.01"
r_texture_stream_max_resolution "128"
r_texture_stream_throttle_count_over_budget "0"
r_texture_nonstreaming_load "1"
r_texture_hookup_uses_threadpool "1"
r_texture_eager_eviction "0"
r_texture_budget_dynamic "1"
r_texture_budget_threshold "0.7"
r_texture_budget_update_period "0.5"
r_texture_pool_reduce_rate "512"
r_texturefilteringquality "0"
r_mipgen_compute_shader "1"
r_fallback_texture_lod_scale "0"
 
// ============================================================
// 09. PHYSICS / RAGDOLLS / DECALS / ROPES / CLOTH
// ============================================================
cl_phys_timescale "1"
cl_phys_sleep_enable "true"
cl_phys_networked_start_sleep "true"
cl_phys_animated_hierarchy "false"
cl_phys_assume_fixed_tick_interval "false"
cl_physics_highlight_active "0"
cl_fasttempentcollision "1000"
phys_dynamic_scaling "false"
phys_log_updaters "0"
phys_powered_ragdoll_debug "0"
phys_show_stats "0"
phys_visualize_traces "0"
phys_expensive_shape_threshold "100"
phys_highlight_expensive_objects_strength "0"
phys_threaded_cloth_bone_update "1"
phys_threaded_kinematic_bone_update "1"
phys_threaded_transform_update "1"
phys_cull_internal_mesh_contacts "true"
phys_agg_world_compounds "0"
phys_continuous_kinematic_update "0"
props_break_max_pieces_perframe "0"
props_break_apply_radial_forces "false"
func_break_max_pieces "1"
citadel_breakable_prop_breakable_enabled "1"
g_debug_ragdoll_visualize "0"
g_ragdoll_fadespeed "999"
g_ragdoll_important_maxcount "1"
g_ragdoll_maxcount "1"
ragdoll_lru_debug_removal "0"
ragdoll_parallel_pose_control "1"
cl_disable_ragdolls "0" // COMPLOCK toggle (Nov 20): ragdolls back on so Doorman's ult victims don't fade (was 1, about +2.6% avg FPS)
cl_ragdoll_limit "-1"
cl_ragdoll_default_scale "0"
ai_force_serverside_ragdoll "1"
ai_use_async_ragdoll_fixup "true"
r_drawdecals "1"
r_decals "1"
r_removedecals "1"
r_decals_max_on_deformables "0"
r_decals_overlap_threshold "5"
r_decals_default_fade_duration "1"
r_decals_default_start_fade "0.001"
r_character_decal_resolution "1"
r_character_decal_monitor_render_res "64"
r_character_decal_monitor_draw_frustum "0"
r_character_decal_monitor_emissive "0"
r_character_decal_renderdoc_capture "0"
r_reset_character_decals "0"
rope_collide "0"
rope_subdiv "0"
rope_wind_dist "0"
rope_smooth_enlarge "0"
rope_smooth_maxalpha "0"
rope_smooth_maxalphawidth "0"
rope_smooth_minalpha "0"
rope_smooth_minwidth "0"
r_ropetranslucent "false"
r_drawropes "false"
cloth_update "1"
cloth_sim_on_tick "0"
cloth_filter_transform_stateless "0"
presettle_cloth_iterations "0"
pred_cloth_pos_max "0"
pred_cloth_pos_multiplier "0"
pred_cloth_pos_strength "0"
pred_cloth_rot_high "0"
pred_cloth_rot_low "0"
pred_cloth_rot_multiplier "0"
violence_hblood "0"
violence_ablood "0"
violence_hgibs "0"
violence_agibs "0"
 
// ============================================================
// 10. SKY / FOG / GRASS / WEATHER / WIND
// ============================================================
r_drawskybox "0"
r_draw3dskybox "0"
r_monitor_3dskybox "0"
r_enable_volume_fog "0"
r_enable_gradient_fog "0"
r_enable_cubemap_fog "0"
r_citadel_fog_quality "0"
volume_fog_intermediate_textures_hdr "0"
volume_fog_enable_jitter "0"
volume_fog_density_scale "0"
volume_fog_temporal_filter "0"
fog_enable "false"
fog_enableskybox "false"
r_grass_quality "0"
r_grass_start_fade "0"
r_grass_end_fade "0"
r_grass_allow_flattening "0"
r_grass_density_mode "0"
r_grass_vertex_lighting "0"
r_grass_alpha_test "0"
r_RainParticleDensity "0"
r_RainAllowInSplitScreen "0"
r_debug_precipitation "0"
r_world_wind_strength "0"
r_world_wind_frequency_grass "0"
r_world_wind_frequency_trees "0"
thumper_use_plane_reflection "false"
wind_system_temporal_smoothing "false"
wind_system_default_resolution_xy "0"
 
// ============================================================
// 11. POST-PROCESSING / VIEWMODEL / FLASHLIGHT / HAIR / CHARACTERS
// ============================================================
r_citadel_depthoffield_enable "false"
r_depth_of_field "0"
r_dof_override "0"
r_effects_bloom "0"
r_post_bloom "0"
r_postprocess_enable "false"
r_citadel_enable_pano_world_blur "0"
r_citadel_cloak_blur_amount "0"
r_citadel_cloak_refract_amount "0"
r_flashlightambient "0"
r_flashlightbrightness "0"
r_flashlightfar "0"
r_flashlightfov "90"
r_flashlightlinear "0"
r_flashlightshadowatten "0"
r_flashlightlockposition "0"
r_flashlightvisualizetrace "0"
r_flashlightconstant "0"
r_drawviewmodel "false"
default_fov "0"
viewmodel_fov "0"
r_skinning_enabled "1"
r_morphing_enabled "false"
r_smooth_morph_normals "0"
r_enable_rigid_animation "false"
r_render_hair "false"
r_haircull_percent "100"
r_hair_ao "0"
r_hair_indirect_transmittance "false"
r_hair_meshshader "0"
r_hair_shadowtile "false"
r_force_thick_hair "0"
enable_boneflex "0"
cl_eye_yaw_multiplier "0"
cl_enable_eye_occlusion "false"
cl_skel_constraints_enable "0"
r_citadel_clip_sphere_min_opacity "0"
 
// ============================================================
// 12. OUTLINES / GLOW (NPR, glow, outline)
// ============================================================
r_citadel_glow_health_bar_debug "false"
r_citadel_selection_outline2_offset "0"
r_citadel_selection_outline2_fade_pow "0"
citadel_player_outline_fade_range_min "inf"
citadel_player_outline_fade_range_max "inf"
r_citadel_npr_force_solid_outline "false"
r_citadel_npr_outlines "true"
r_citadel_npr_outlines_max_dist "1"
r_citadel_selection_outline2_alpha "255"
citadel_boss_glow_disabled "1"
citadel_player_glow_disabled "0"
citadel_trooper_glow_disabled "true" // SQOOKY (26.6): bool written as true, was "1"
citadel_trooper_friendly_glow_disabled "true"
citadel_trooper_outline_enabled "true"
citadel_player_model_force_highest_lod "false"
citadel_use_pvs_for_players "false" // SQOOKY (24.1): was true; true culls players at long range (bad for Vindicta / hyperlining)
 
// ============================================================
// 13. CAMERA
// ============================================================
cam_idealdelta "0"
cam_ideallag "0"
citadel_camera_height "0"
citadel_camera_height_ceiling_distance "0"
citadel_camera_listening_offset "-1"
citadel_camera_pitch_default "0"
citadel_camera_see_distance_max "7000"
citadel_shoot_forward_offset "0"
citadel_stuck_camera_trace_extra_length "0"
citadel_tightcamera_alternative "1"
rpg_camera_yaw "0"
citadel_camera_parrot_smoothing_rate "0"
citadel_camera_wobble_disable "true"
citadel_camera_soft_collision "1" // CUSTOM (Valve default 1): camera eased off walls; CompLock's "0" (Nov 18, pack 23) left the camera behind thin walls, blocking the view
citadel_camera_soft_collision_angle "360"
citadel_camera_soft_collision_multi_thread "8" // Valve default: the wall traces run on worker threads (CompLock's "0" was only for soft collision off)
citadel_camera_use_vmdl_flatten_horizontal "true" // CUSTOM (bigego: false; Valve default true, as in pidjan's): smooths the camera sideways
citadel_camera_use_vmdl_flatten_vertical "true"
citadel_reduce_camera_shake "true"
citadel_melee_shake_amplitude "0"
citadel_melee_shake_duration "0"
zoom_sensitivity_ratio "0.8"
 
// ============================================================
// 14. HUD / UNIT STATUS / DAMAGE / OBJECTIVES
// ============================================================
citadel_damage_text_batching_window_individual "2"
citadel_damage_text_cumulative_mode "1"
citadel_damage_text_batching_window_ability "1000"
citadel_damage_text_show_effectiveness "0"
citadel_damage_text_lifetime "0.5"
citadel_damage_text_lifetime_new "0.75"
citadel_action_refresh_interval "0.11"
// citadel_damage_indicator_height "10"   // CUSTOM: removed, keeps Valve's normal damage-direction indicator
// citadel_damage_indicator_radius "1"   // CUSTOM: removed, keeps Valve's normal damage-direction indicator
// citadel_damage_indicator_width "10"   // CUSTOM: removed, keeps Valve's normal damage-direction indicator
citadel_damage_offscreen_indicator_disabled "false"
citadel_damage_report_enable "1"
citadel_death_replay_enabled "0"
citadel_crosshair_hit_marker_duration "0.00001"
citadel_hud_objective_health_enabled "2"
citadel_hud_objective_health_idle_timeout "0"
citadel_hud_objective_health_debug_show_midboss "false"
citadel_unit_status_max_distance_scale 0.6
citadel_unit_status_min_distance_scale 0.4
citadel_unit_status_healthbar_highlight_speed 100
citadel_unit_status_stamina_low_pips 10
citadel_unit_status_use_new "0"
citadel_unit_status_use_v2 "0"
citadel_unit_status_use_v2_for_nonplayers "0"
citadel_unit_status_dpi "10"
citadel_unit_status_hide_names "1"
citadel_unit_status_old_update_rate "15"
citadel_unit_status_single_bar_mode "false"
citadel_unit_status_delta_decay_rate "10"
citadel_unit_status_delta_decay_delay "0"
citadel_unit_status_allies_see_thru_walls "true"
citadel_unit_status_allies_see_thru_walls_max_distance "40"
citadel_unit_status_breakpoint_line_small_amt "1000000" // COMPLOCK optional (Nov 18): no small tick lines on health bars
citadel_use_vertical_healthbars "0"
citadel_in_world_item_panel_dpi "2"
citadel_outer_radius_scaler "0.25"
citadel_show_chat_wheel_angle_threshold "0"
citadel_enable_new_ping_particle "true"
citadel_arrow_brightness "1"
citadel_match_details_lane_stats_time "360"
citadel_show_survey "true"
citadel_test_ranked_summary "false"
citadel_perf_interval_report_s "100000"
cl_hud_telemetry_frametime_show "0"
cl_frametime_summary_report_detailed "false"
hud_free_cursor "0"
mp_fadetoblack "1"
 
// ============================================================
// 15. MINIMAP
// ============================================================
citadel_minimap_trooper_size "3"
citadel_show_minimap_reveal_indicators "true"
citadel_show_old_neutral_camp_icons "false"
minimap_trooper_update_rate_hz "2"
minimap_update_rate_hz "10"
citadel_minimap_draw_fow "0"
citadel_minimap_show_hitboxes "0"
citadel_minimap_use_effects "0"
citadel_minimap_overlap_scan_distance "0"
citadel_distance_mouse_move_for_minimap_drawing "1"
 
// ============================================================
// 16. CITADEL: MISC (hideout, orbs, bullets, intro, bots, NPC, animations)
// ============================================================
citadel_hideout_ball_show_juggle_count "1"
citadel_hideout_ball_show_juggle_fx "1"
citadel_hideout_enable_testing_tools "false"
citadel_orb_debug_draw_state "1"
citadel_cinematic_intro_duration_npc "0.01"
citadel_cinematic_intro_duration_player "0.01"
citadel_cinematic_intro_enabled "-1"
citadel_fibonnaci_sphere_trace_los_max "80"
citadel_bullet_log_entities_hit "0"
citadel_bullet_tracer_recycling_enabled "1"
citadel_bullet_time_warp_decay_percent "1"
citadel_bullet_shot_offset_fade_time "0"
citadel_movement_debugdraw "0"
citadel_per_weapon_per_surface_impact_effects "1"
citadel_portrait_world_renderer_off "1"
citadel_portrait_unit_ag2_enable "false"
citadel_bot_brain_disable_attacks "0"
citadel_bot_brain_disable_movement "0"
citadel_npc_force_animate_every_tick "false"
citadel_npc_disable_cockroaches "true"
citadel_npc_disable_floor_point_caching "false"
citadel_ag2_controller_parallel_update_enabled "1"
citadel_player_anim_debug "0"
citadel_player_debug_animgraph_movement "0"
citadel_enable_vdata_sound_preload "true"
modifier_aura_debug "0"
zipline_use_new_latch "0"
 
// ============================================================
// 17. PANORAMA UI
// ============================================================
panorama_min_comp_layer_cache_cost "0"
panorama_box_shadow_no_comp_layer "false"
panorama_max_fps "30"
panorama_max_overlay_fps "30"
panorama_transition_time_factor "2"
panorama_async_compute_mipgen "1"
panorama_use_new_occlusion_invalidation "1"
panorama_temp_comp_layer_min_dimension "128"
panorama_comp_layer_lru_lifetime "4"
panorama_panel_occlusion "0" // COMPLOCK (Nov 19): was true (Valve default)
panorama_clear_frames_on_device_restore "0"
panorama_disable_descendant_filtering "true"
panorama_draw_text_fast_path "1"
panorama_draw_text_fast_path_text_shadow "1"
panorama_hsbc_through_fast_path "1"
panorama_script_cache_enabled "1"
panorama_use_backbuffer_directly "1"
panorama_disable_box_shadow "1"
panorama_disable_blur "1"
panorama_allow_transitions "false"
panorama_joystick_enabled "0"
panorama_js_minidumps "1"
panorama_disable_render_target_cache "0"
panorama_skip_composition_layer_content_paint "1"
panorama_classes_perf_warning_threshold_ms "0.75"
v8_maximum_heap_size_mb "1024"
 
// ============================================================
// 18. INPUT / MOUSE / KEYBOARD
// ============================================================
in_button_double_press_window "0.3"
input_virtualization_block_mouse "1"
m_filter "0"
m_mouseaccel1 "0"
m_mouseaccel2 "0"
m_mousespeed "0"
m_rawinput "1"
cl_input_enable_raw_keyboard "true"
cl_joystick_enabled "0"
steam_inputhandler_enabled "false"
 
// ============================================================
// 19. AI / ANIMGRAPH / IK
// ============================================================
ai_think_interval_lod_very_low "2"
ai_think_interval_lod_low "1"
ai_think_interval_lod_med "0.4"
ai_think_interval "0.3"
ai_disabled "0"
ai_strong_optimizations_no_checkstand "1"
ai_use_visibility_cache "1"
ai_foot_sweep_enable "false"
ai_gather_conditions_async "true"
ai_lod_auto_enabled "true"
ai_async_queue_max_jobs "1"
think_limit "10"
animgraph_enable "1"
animgraph_enable_parallel_op_evaluation "1"
animgraph_enable_parallel_preupdate "1"
animgraph_parallel_postdataupdate "1"
animgraph_enable_dirty_netvar_optimization "1"
animgraph_draw_traces "0"
animgraph_record_all "0"
animgraph_footlock_enabled "false"
animgraph_footlock_ik_enable "false"
animgraph_footlock_calculate_tilt "false"
animgraph_footlock_ground_roll "false"
animgraph_footlock_hip_offset_enable "false"
animgraph_footlock_trace_ground_enabled "false"
animgraph_footlock_use_hip_shift "false"
animgraph_slowdownonslopes_enabled "false"
anim_decode_forcewritealltransforms "true"
ik_constraints_enabled "false"
ik_enable "false"
ik_fabrik_align_chain "0"
ik_fabrik_backwards_enabled "false"
ik_fabrik_forwards_enabled "false"
ik_final_fixup_enable "0"
ik_planetilt_enable "false"
ik_debug_dogleg3bone_enabled "false"
ik_debug_fabrik_backwards_enabled "false"
ik_debug_fabrik_forwards_enabled "false"
nav_gen_connect_dist_a "2.0"
nav_edit_use_camera "0"
 
// ============================================================
// 20. AUDIO / STEAM AUDIO / VOICE
// ============================================================
audio_viewing_damage_decay_time "0"
audio_viewing_damage_hold_time "0"
audio_enable_vmix_mastering "false"
audio_enable_spawn_mask_mix_layer "false"
audio_enclosure_calc_enabled "0"
audio_relevance_debug_enabled "0"
snd_mix_async "1"
soundsystem_update_async "1"
snd_mixahead "0.01" // SQOOKY (24.1): was 0.025; less audio delay (~10 ms instead of ~25 ms)
snd_use_baked_occlusion "1"
snd_occlusion_rays "0"
snd_occlusion_bounces "0"
snd_occlusion_debug "0"
snd_sound_areas_debug "0"
snd_event_cone_debug "0"
snd_report_audio_nan "1"
snd_soundmixer_version "1"
snd_soundmixer "Default_Mix"
snd_soundmixer_update_maximum_frame_rate "0"
snd_ui_positional "1" // PIDJAN (17 Dec): was 0; 1 is the value in Valve's gameinfo
snd_ui_spatialization_spread "2.4"
snd_envelope_rate "100.0"
snd_boxverb_simd "false"
snd_diffusor_simd "true"   // CUSTOM: SIMD path for the audio diffusor (CPU)
snd_enable_subgraph_corenull_passthrough "false"
snd_disable_mixer_duck "1"
snd_spatialize_lerp "0"
snd_steamaudio_enable_ordertruncated_ambisonics_hrtf "0"
snd_steamaudio_enable_occlusion_caching "1"
snd_steamaudio_enable_editor_profiling "0"
snd_steamaudio_enable_reverb "0"
snd_steamaudio_enable_pathing "0"
snd_steamaudio_load_reverb_data "0"
snd_steamaudio_load_pathing_data "0"
snd_steamaudio_load_dimensions_data "1"
snd_steamaudio_load_materials_data "0"
snd_steamaudio_load_occlusion_data "0"
snd_steamaudio_enable_custom_hrtf "0"
snd_steamaudio_active_hrtf "0"
snd_steamaudio_reverb_update_rate "10.0"
snd_steamaudio_ir_duration "1.0"
snd_steamaudio_invalid_path_length "0.0"
snd_steamaudio_reverb_order_rendering "0"
snd_steamaudio_reverb_level_db "-6"
snd_steamaudio_num_threads "4"
snd_steamaudio_num_diffuse_samples "512"
snd_steamaudio_max_occlusion_samples "32"
snd_steamaudio_pathing_order "3"
snd_steamaudio_pathing_order_rendering "3"
snd_steamaudio_enable_perspective_correction "0"
snd_steamaudio_baked_dimensions_probelookup_usealternate "1"
snd_steamaudio_custombake_dimensions_outsidefield_bake_enabled "0"
snd_steamaudio_custombake_dimensions_size_and_inout_bake_enabled "1"
snd_steamaudio_custombake_dimensions_smallsizefield_bake_enabled "0"
snd_steamaudio_dimensions_grid_height_max "100"
snd_steamaudio_dimensions_max_ray_length "2500"
snd_steamaudio_max_probes_customdata_dimensions "100000"
snd_sos_max_event_base_depth "10"
snd_event_browser_default_stack "citadel_default_3d"
snd_event_browser_focus_events "true"
sos_use_guid_filter "1"
soundscape_radius_debug "0"
soundscape_update_include_bots "0"
disable_source_soundscape_trace "1"
update_voices_low_priority "true"
run_voicecontainer_async "1"
voice_in_process "1"
voice_input_stallout "0.5"
reset_voice_on_input_stallout "0"
voice_always_sample_mic "0"
cl_disconnect_soundevent "citadel.convar.stop_all_game_layer_soundevents"
dsp_volume "0"
speaker_config "0"
closecaption "false"
cc_captiontrace "0"
 
// ============================================================
// 21. MATCHMAKING / GAME
// ============================================================
mp_allowspectators "0"
spec_replay_enable "0"
mm_idle_enabled "false"
mm_idle_show_warning_at_s "999"
mm_prefer_solo_only "true"
 
// ============================================================
// 22. DEBUG / CONSOLE / PROFILING
// ============================================================
vprof_on "0"
debug_draw_enable "false"
show_visibility_boxes "0"
r_drawdevvisualizers "0"
r_citadel_gpu_debug_draw "0"
r_show_gpu_memory_visualizer "0"
r_showdebugrendertarget "0"
r_debug_draw_safe_area_insets "0"
imgui_debug_draw_dashboard_window "0"
imgui_enable "0"
imgui_enable_input "0"
imgui_temp_enable "0"
con_enable "true"




        "rate"
        {
            "min"       "133120" // VALVE (build 6863): was 98304
            "default"   "786432"
            "max"       "1000000"
        }


        

        "voice_always_sample_mic"               
        {
            "version"   "2"
            "default"   "0"
        }

        
        "cl_async_usercmd_send_disabled_recvmargin_min" "0.5"
        "cl_async_usercmd_send" "true"


        "speaker_config"
        {
            "min"       "0"
            "default"   "0"
            "max"       "2"
        }

    }

    Memory
    {
        "EstimatedMaxCPUMemUsageMB" "1"
        "EstimatedMinGPUMemUsageMB" "1"
        "ShowInsufficientPageFileMessageBox" "1"
        "ShowLowAvailableVirtualMemoryMessageBox" "1"
    }
}
// bigego + shintt