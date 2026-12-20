"""Read-only model discovery. The native caller supplies credentials on stdin only."""
import json
import re
import sys
import time
from urllib.error import HTTPError, URLError
from urllib.parse import parse_qs, urlencode, urlsplit
from urllib.request import HTTPRedirectHandler, ProxyHandler, Request, build_opener

USER_AGENT = "AresDive/0.1"
MAX_ERROR_BODY = 2048


class CatalogError(Exception):
    def __init__(self, code: str, message: str):
        super().__init__(message)
        self.code = code
        self.message = message


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


def _scrub(text: str, secret: str) -> str:
    if not text:
        return ""
    cleaned = text.replace("\r", " ").replace("\n", " ").strip()
    if secret and len(secret) >= 4:
        cleaned = cleaned.replace(secret, "[oculta]")
    return cleaned[:240]


def _extract_error_detail(raw_body: bytes, secret: str) -> tuple[str, bool]:
    """Return (safe_summary, is_html) from a bounded HTTP error body."""
    if not raw_body:
        return "", False
    sample = raw_body[:MAX_ERROR_BODY].decode("utf-8", errors="replace")
    stripped = sample.lstrip()
    is_html = stripped.startswith("<") or "cloudflare" in sample.lower() or "error code: 1010" in sample.lower()
    if is_html:
        return "", True
    try:
        parsed = json.loads(sample)
        if isinstance(parsed, dict):
            err = parsed.get("error")
            if isinstance(err, dict):
                msg = err.get("message") or err.get("status") or err.get("code") or ""
                return _scrub(str(msg), secret), False
            if isinstance(err, str):
                return _scrub(err, secret), False
            detail = parsed.get("detail")
            if isinstance(detail, dict):
                msg = detail.get("message") or detail.get("status") or ""
                return _scrub(str(msg), secret), False
            if isinstance(detail, str):
                return _scrub(detail, secret), False
            msg = parsed.get("message") or ""
            return _scrub(str(msg), secret), False
    except ValueError:
        pass
    return _scrub(sample, secret), False


def classify_http_error(status: int, raw_body: bytes, secret: str) -> tuple[str, str]:
    detail, is_html = _extract_error_detail(raw_body, secret)
    low = detail.lower()
    scope_hit = any(k in low for k in (
        "permission", "scope", "missing_permission", "models_read", "not authorized to list",
        "forbidden", "insufficient", "access to this endpoint", "read models",
    ))
    invalid_hit = any(k in low for k in (
        "invalid_api_key", "invalid api key", "incorrect api key", "expired",
        "unauthenticated", "authentication failed", "invalid xi-api-key",
    ))
    if status == 403 and is_html:
        return (
            "blocked",
            "El servicio bloqueó la consulta de modelos. Esto no significa que la clave sea inválida.",
        )
    if (status in (401, 403)) and scope_hit and not invalid_hit:
        return (
            "missing_scope",
            "La clave parece válida pero no tiene permiso para listar modelos. Escribe el ID o elige uno sugerido.",
        )
    if status == 401:
        suffix = f" ({detail})" if detail and "invalid" not in low else ""
        return ("invalid_key", f"La clave no es válida o caducó{suffix}.")
    if status == 403:
        return (
            "missing_scope",
            "Sin permiso para listar modelos. Puedes escribir el ID manualmente o elegir uno sugerido.",
        )
    if status == 404:
        return ("no_catalog", "Este servicio no publica una lista de modelos en esa URL.")
    if status == 429:
        return ("rate_limited", "Demasiadas consultas. Reintenta en unos segundos.")
    return ("unknown", f"No se pudo consultar el catálogo (HTTP {status}).")


def fetch(url, headers, timeout, secret=""):
    # No forwarding API keys to redirect targets or environment proxies.
    req_headers = {"User-Agent": USER_AGENT, "Accept": "application/json", **headers}
    opener = build_opener(ProxyHandler({}), NoRedirect())
    last_exc = None
    for attempt in range(2):
        try:
            with opener.open(Request(url, headers=req_headers), timeout=timeout) as response:
                body = response.read(16_777_217)
                if len(body) > 16_777_216:
                    raise CatalogError("no_catalog", "El catálogo es demasiado grande.")
                return json.loads(body)
        except HTTPError as exc:
            if exc.code >= 500 and attempt == 0:
                last_exc = exc
                time.sleep(0.35)
                continue
            raise
        except (TimeoutError, URLError) as exc:
            if attempt == 0:
                last_exc = exc
                time.sleep(0.35)
                continue
            raise
    if last_exc is not None:
        raise last_exc


def bedrock(region, key):
    import boto3
    from botocore.config import Config
    credentials = json.loads(key) if key else {}
    if not isinstance(credentials, dict) or set(credentials) - {
        'aws_access_key_id', 'aws_secret_access_key', 'aws_session_token'
    }:
        raise CatalogError("invalid_key", "Revisa las credenciales de AWS.")
    client = boto3.client('bedrock', region_name=region, **credentials,
                          config=Config(connect_timeout=5, read_timeout=10, retries={'max_attempts': 1}))
    return [m['modelId'] for m in client.list_foundation_models()['modelSummaries']]


def vertex_headers(project):
    import google.auth
    from google.auth.transport.requests import Request as Refresh
    credentials, _ = google.auth.default(scopes=['https://www.googleapis.com/auth/cloud-platform'])
    credentials.refresh(Refresh())
    return {'Authorization': 'Bearer ' + credentials.token, 'X-Goog-User-Project': project}


def route(p):
    provider, key = p['provider'], p['key']
    base = (p['endpoint'] or p['default']).rstrip('/')
    headers = {'Authorization': 'Bearer ' + key} if key else {}
    suffix = '/models'
    query = {}
    if provider == 'Google Vertex AI':
        region = p['region']
        if not re.fullmatch('[a-z0-9-]+', region) or not p['project']:
            raise CatalogError("unknown", "Indica proyecto y región de Vertex AI.")
        host = '' if region == 'global' else region + '-'
        base = 'https://' + host + 'aiplatform.googleapis.com/v1beta1/publishers/google'
        headers = vertex_headers(p['project'])
    elif provider == 'Azure OpenAI':
        headers = {'api-key': key}
        if not base.endswith('/openai/v1'):
            base += '/v1' if base.endswith('/openai') else '/openai/v1'
    elif provider == 'Anthropic':
        headers = {'x-api-key': key, 'anthropic-version': '2023-06-01'}
        query['limit'] = 100
    elif provider == 'ElevenLabs':
        headers = {'xi-api-key': key}
    elif provider == 'Google Gemini':
        headers = {'x-goog-api-key': key}
        query['pageSize'] = 100
        if not base.endswith(('/v1', '/v1beta', '/v1alpha')):
            base += '/v1beta'
    elif provider == 'Ollama':
        suffix = '/tags' if base.endswith('/api') else '/api/tags'
    elif provider == 'Cloudflare Workers AI':
        suffix = '/models/search' if base.endswith('/ai') else '/ai/models/search'
        query.update(page=1, per_page=50)
    if provider in ('Anthropic', 'Cohere', 'Hugging Face') and not base.endswith('/v1'):
        base += '/v1'
    url = base + suffix
    parsed = urlsplit(url)
    if parsed.scheme != 'https' and not (parsed.scheme == 'http' and parsed.hostname in ('127.0.0.1', 'localhost', '::1')):
        raise CatalogError("unknown", "Revisa la URL del servicio.")
    return url, headers, query


def ids(page, provider):
    if isinstance(page, list):
        rows = page
    elif isinstance(page, dict):
        rows = next((page[k] for k in ('data', 'models', 'results', 'result', 'publisherModels')
                     if isinstance(page.get(k), list)), None)
    else:
        rows = None
    if rows is None:
        raise CatalogError("no_catalog", "Este servicio no publicó una lista de modelos compatible.")
    for row in rows:
        if isinstance(row, str):
            yield row
        elif isinstance(row, dict):
            if provider == 'Replicate' and row.get('owner') and row.get('name'):
                yield row['owner'] + '/' + row['name']
            elif provider in ('Google Gemini', 'Google Vertex AI'):
                yield row.get('name', '').split('models/')[-1]
            elif provider in ('Ollama', 'Cohere', 'Cloudflare Workers AI'):
                yield row.get('name') or row.get('model')
            elif provider == 'ElevenLabs':
                yield row.get('model_id') or row.get('id') or row.get('name')
            else:
                yield row.get('id') or row.get('name')


def next_page(page, query):
    if not isinstance(page, dict):
        return None
    if page.get('nextPageToken'):
        return dict(query, pageToken=page['nextPageToken'])
    if page.get('next_page_token'):
        return dict(query, page_token=page['next_page_token'])
    if page.get('has_more') and page.get('last_id'):
        return dict(query, after_id=page['last_id'])
    if page.get('next'):
        cursor = parse_qs(urlsplit(page['next']).query).get('cursor')
        if cursor:
            return dict(query, cursor=cursor[0])
    info = page.get('result_info') or {}
    if info.get('page', 1) < info.get('total_pages', 1):
        return dict(query, page=info['page'] + 1)
    return None


def discover(p, request=fetch):
    provider = p['provider']
    if provider == 'Amazon Bedrock':
        return bedrock(p['region'], p['key'])
    url, headers, query = route(p)
    found = set()
    seen = set()
    end = time.monotonic() + 25
    while query is not None:
        target = url + ('?' + urlencode(query) if query else '')
        if target in seen or len(seen) >= 200 or time.monotonic() >= end:
            raise CatalogError("network", "El catálogo no terminó de cargar. Vuelve a intentarlo.")
        seen.add(target)
        page = request(target, headers, min(12, max(1, end - time.monotonic())))
        for value in ids(page, provider):
            if isinstance(value, str) and 0 < len(value.strip()) <= 200 and value.isprintable() and (not p['key'] or p['key'] not in value):
                found.add(value.strip())
        query = next_page(page, query)
    return sorted(found, key=str.casefold)


def run_discovery(payload: dict, request=fetch) -> dict:
    secret = payload.get('key', '') if isinstance(payload, dict) else ''
    try:
        return {'models': discover(payload, request=request)}
    except CatalogError as exc:
        return {'code': exc.code, 'error': exc.message}
    except HTTPError as exc:
        try:
            body = exc.read(MAX_ERROR_BODY)
        except Exception:
            body = b''
        code, message = classify_http_error(exc.code, body, secret)
        return {'code': code, 'error': message}
    except (TimeoutError, URLError):
        return {'code': 'network', 'error': 'Sin conexión al catálogo. Revisa la URL y el servicio.'}
    except ImportError:
        return {'code': 'unknown', 'error': 'Falta el SDK del proveedor en el entorno de Python.'}
    except ValueError:
        return {'code': 'no_catalog', 'error': 'El servicio devolvió una respuesta no válida (no JSON).'}
    except Exception:
        return {'code': 'unknown', 'error': 'No se pudo leer el catálogo. Comprueba la configuración del proveedor.'}


def main():
    payload = json.load(sys.stdin.buffer)
    result = run_discovery(payload)
    print(json.dumps(result, ensure_ascii=True))


if __name__ == '__main__':
    main()
