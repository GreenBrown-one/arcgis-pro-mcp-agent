using System.Runtime.CompilerServices;
using ArcGIS.Desktop.Core;
using ArcGIS.Desktop.Framework.Threading.Tasks;
using ArcGISProAgent.Contracts;
using ArcGISProAgent.GeoVault;

namespace ArcGISProAgent.AddIn;

/// <summary>The only Add-In bridge handler. Keep raw dispatcher calls behind this boundary.</summary>
internal sealed class GeoVaultDispatchBoundary : IDisposable
{
    private sealed class ProjectGeneration { public string Id { get; } = Guid.NewGuid().ToString("N"); }
    private readonly ConditionalWeakTable<Project, ProjectGeneration> _generations = new();
    private readonly GeoVaultHost _host = new(ProtectedLocalStore.DefaultDirectory);
    private readonly ArcGisOperationDispatcher _dispatcher = new();

    public Task<BridgeResponse> DispatchAsync(BridgeRequest request, CancellationToken ct) =>
        _host.DispatchAsync(request, ProjectIdentityAsync, _dispatcher.DispatchAsync, ct);

    private Task<string> ProjectIdentityAsync(CancellationToken ct) => QueuedTask.Run(() =>
    {
        ct.ThrowIfCancellationRequested();
        var project = Project.Current;
        // Include instance generation so closing/reopening the same path revokes old handles.
        return project is null ? "no-active-project" : System.Text.Json.JsonSerializer.Serialize(
            new[] { project.Path ?? "unsaved", _generations.GetValue(project, _ => new ProjectGeneration()).Id });
    });

    public void Dispose() => _host.Dispose();
}
