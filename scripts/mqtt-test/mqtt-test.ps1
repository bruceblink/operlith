[CmdletBinding()]
param(
    [ValidateSet("up", "status", "test", "down", "clean")]
    [string]$Command = "status"
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$ScriptDirectory = Split-Path -Parent $MyInvocation.MyCommand.Path
$RepositoryRoot = Split-Path -Parent (Split-Path -Parent $ScriptDirectory)
$ComposeFile = Join-Path $ScriptDirectory "compose.yaml"
$ProjectName = "operlith-mqtt-test"
$TestHost = "127.0.0.1"
$TestPort = "18883"
$CargoWrapper = Join-Path $RepositoryRoot "scripts\windows\invoke-cargo-msvc.ps1"
$DockerLifecycleScript = Join-Path $RepositoryRoot "scripts\windows\docker-test-lifecycle.ps1"
$DockerTestContainers = @("operlith-mqtt-test")

. $DockerLifecycleScript

function Invoke-MqttCompose {
    param([Parameter(Mandatory = $true)][string[]]$Arguments)

    & docker compose --project-name $ProjectName --file $ComposeFile @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "docker compose failed with exit code $LASTEXITCODE"
    }
}

function Wait-MqttHealthy {
    for ($attempt = 1; $attempt -le 30; $attempt++) {
        $health = & docker inspect --format "{{if .State.Health}}{{.State.Health.Status}}{{else}}{{.State.Status}}{{end}}" operlith-mqtt-test
        if ($LASTEXITCODE -eq 0 -and $health -eq "healthy") {
            Write-Host "[mqtt-test] Mosquitto is healthy: eclipse-mosquitto:2.0.20 at $TestHost port $TestPort"
            return
        }
        Start-Sleep -Seconds 1
    }
    throw "Mosquitto did not become healthy within 30 seconds"
}

function Start-MqttTest {
    Repair-OperlithDockerTestContainers `
        -ContainerNames $DockerTestContainers `
        -LogPrefix "mqtt-test" | Out-Null
    try {
        Invoke-MqttCompose -Arguments @("up", "--detach")
        Wait-MqttHealthy
    } catch {
        Write-Warning "[mqtt-test] Mosquitto fixture is unavailable; recreating its container before retrying."
        Recreate-OperlithDockerTestContainers `
            -ContainerNames $DockerTestContainers `
            -LogPrefix "mqtt-test"
        Invoke-MqttCompose -Arguments @("up", "--detach")
        Wait-MqttHealthy
    }
}

switch ($Command) {
    "up" {
        Start-MqttTest
    }
    "status" {
        Invoke-MqttCompose -Arguments @("ps")
        Write-Host ("[mqtt-test] Endpoint: mqtt://{0}:{1}" -f $TestHost, $TestPort)
    }
    "test" {
        Start-MqttTest
        $env:OPERLITH_TEST_MQTT_HOST = $TestHost
        $env:OPERLITH_TEST_MQTT_PORT = $TestPort
        & powershell -NoProfile -ExecutionPolicy Bypass -File $CargoWrapper test --locked -p operlith-infra-mqtt --features native --test docker_mqtt
        if ($LASTEXITCODE -ne 0) {
            throw "MQTT Docker integration test failed with exit code $LASTEXITCODE"
        }
        Write-Host "[mqtt-test] Passed against local Docker operlith-mqtt-test; retained test messages are cleared by the integration test and the container remains running for reuse."
    }
    "down" {
        Invoke-MqttCompose -Arguments @("down")
        Write-Host "[mqtt-test] Stopped operlith-mqtt-test; no named volume is retained."
    }
    "clean" {
        Invoke-MqttCompose -Arguments @("down", "--volumes", "--remove-orphans")
        Write-Host "[mqtt-test] Removed operlith-mqtt-test resources; no named volume is retained."
    }
}
