package com.sello.app

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.AutoAwesomeMotion
import androidx.compose.material.icons.rounded.Collections
import androidx.compose.material.icons.rounded.Memory
import androidx.compose.material.icons.rounded.PlayCircle
import androidx.compose.material.icons.rounded.Speed
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.unit.sp
import androidx.navigation.NavGraph.Companion.findStartDestination
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import com.sello.app.data.SelloRepository
import com.sello.app.ui.screens.BenchmarkScreen
import com.sello.app.ui.screens.ConverterScreen
import com.sello.app.ui.screens.GalleryScreen
import com.sello.app.ui.screens.PlayerScreen
import com.sello.app.ui.screens.SystemScreen
import com.sello.app.ui.theme.SelloStudioTheme
import com.sello.app.ui.theme.SelloTeal
import com.sello.app.ui.theme.SelloTextMuted
import com.sello.app.ui.theme.StudioBg
import com.sello.app.ui.theme.StudioSurface

private enum class AppTab(
    val route: String,
    val label: String,
    val icon: ImageVector,
) {
    GALLERY("gallery", "Galería", Icons.Rounded.Collections),
    PLAYER("player", "Reproducir", Icons.Rounded.PlayCircle),
    CONVERTER("converter", "Convertir", Icons.Rounded.AutoAwesomeMotion),
    BENCHMARK("benchmark", "Bench", Icons.Rounded.Speed),
    SYSTEM("system", "Sistema", Icons.Rounded.Memory),
}

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val repository = SelloRepository(applicationContext)
        setContent {
            SelloStudioTheme {
                SelloStudioApp(repository = repository)
            }
        }
    }
}

@Composable
private fun SelloStudioApp(repository: SelloRepository) {
    val navController = rememberNavController()
    val backStack by navController.currentBackStackEntryAsState()
    val currentRoute = backStack?.destination?.route

    var activePlayerPath by remember { mutableStateOf<String?>(null) }
    var activeInspectPath by remember { mutableStateOf<String?>(null) }

    fun navigateToTab(tab: AppTab) {
        navController.navigate(tab.route) {
            popUpTo(navController.graph.findStartDestination().id) {
                saveState = true
            }
            launchSingleTop = true
            restoreState = true
        }
    }

    Scaffold(
        containerColor = StudioBg,
        bottomBar = {
            NavigationBar(containerColor = StudioSurface) {
                AppTab.entries.forEach { tab ->
                    val selected = currentRoute == tab.route
                    NavigationBarItem(
                        selected = selected,
                        onClick = { navigateToTab(tab) },
                        icon = { Icon(tab.icon, contentDescription = tab.label) },
                        label = { Text(tab.label, fontSize = 10.sp, maxLines = 1) },
                        colors = NavigationBarItemDefaults.colors(
                            selectedIconColor = SelloTeal,
                            selectedTextColor = SelloTeal,
                            indicatorColor = SelloTeal.copy(alpha = 0.16f),
                            unselectedIconColor = SelloTextMuted,
                            unselectedTextColor = SelloTextMuted,
                        ),
                    )
                }
            }
        },
    ) { innerPadding ->
        NavHost(
            navController = navController,
            startDestination = AppTab.GALLERY.route,
            modifier = Modifier.padding(innerPadding),
        ) {
            composable(AppTab.GALLERY.route) {
                GalleryScreen(
                    repository = repository,
                    onOpenPlayer = { path ->
                        activePlayerPath = path
                        navigateToTab(AppTab.PLAYER)
                    },
                    onOpenInspector = { path ->
                        activeInspectPath = path
                        navigateToTab(AppTab.SYSTEM)
                    },
                    onGoToBenchmarks = { navigateToTab(AppTab.BENCHMARK) },
                    onGoToConverter = { navigateToTab(AppTab.CONVERTER) },
                )
            }
            composable(AppTab.PLAYER.route) {
                PlayerScreen(
                    repository = repository,
                    filePath = activePlayerPath,
                    onBack = { navigateToTab(AppTab.GALLERY) },
                    onOpenInspector = { path ->
                        activeInspectPath = path
                        navigateToTab(AppTab.SYSTEM)
                    },
                )
            }
            composable(AppTab.CONVERTER.route) {
                ConverterScreen(
                    repository = repository,
                    onOpenPlayer = { path ->
                        activePlayerPath = path
                        navigateToTab(AppTab.PLAYER)
                    },
                )
            }
            composable(AppTab.BENCHMARK.route) {
                BenchmarkScreen(repository = repository)
            }
            composable(AppTab.SYSTEM.route) {
                SystemScreen(
                    repository = repository,
                    inspectPath = activeInspectPath,
                )
            }
        }
    }
}
