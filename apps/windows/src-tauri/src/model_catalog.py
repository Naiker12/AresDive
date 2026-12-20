"""Read-only model discovery. The native caller supplies credentials on stdin only."""
import json
import re
import sys
import time
from urllib.error import HTTPError, URLError
from urllib.parse import parse_qs, urlencode, urlsplit
from urllib.request import HTTPRedirectHandler, ProxyHandler, Request, build_opener


class CatalogError(Exception):
    pass


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


def fetch(url, headers, timeout):
    # No forwarding API keys to redirect targets or environment proxies.
    opener = build_opener(ProxyHandler({}), NoRedirect())
    with opener.open(Request(url, headers=headers), timeout=timeout) as response:
        body = response.read(16_777_217)
        if len(body) > 16_777_216:
            raise CatalogError("El catálogo es demasiado grande.")
        return json.loads(body)


def bedrock(region, key):
    import boto3
    from botocore.config import Config
    credentials = json.loads(key) if key else {}
    if not isinstance(credentials, dict) or set(credentials) - {
        'aws_access_key_id', 'aws_secret_access_key', 'aws_session_token'
    }:
        raise CatalogError("Revisa las credenciales de AWS.")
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
            raise CatalogError("Indica proyecto y región de Vertex AI.")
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
    if parsed.scheme != 'https' and not (parsed.scheme == 'http' and parsed.hostname in ('127.0.0.1','localhost','::1')):
        raise CatalogError("Revisa la URL del servicio.")
    return url, headers, query


def ids(page, provider):
    if isinstance(page, list):
        rows = page
    else:
        rows = next((page[k] for k in ('data','models','results','result','publisherModels')
                     if isinstance(page.get(k), list)), None)
    if rows is None:
        raise CatalogError("Este servicio no publicó una lista de modelos compatible.")
    for row in rows:
        if isinstance(row, str):
            yield row
        elif isinstance(row, dict):
            if provider == 'Replicate' and row.get('owner') and row.get('name'):
                yield row['owner'] + '/' + row['name']
            elif provider in ('Google Gemini','Google Vertex AI'):
                yield row.get('name', '').split('models/')[-1]
            elif provider in ('Ollama','Cohere','Cloudflare Workers AI'):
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
        # Use only the cursor, never a URL received from a remote service.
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
            raise CatalogError("El catálogo no terminó de cargar. Vuelve a intentarlo.")
        seen.add(target)
        page = request(target, headers, min(12, max(1, end-time.monotonic())))
        for value in ids(page, provider):
            if isinstance(value, str) and 0 < len(value.strip()) <= 200 and value.isprintable() and (not p['key'] or p['key'] not in value):
                found.add(value.strip())
        query = next_page(page, query)
    return sorted(found, key=str.casefold)


def main():
    try:
        result = {'models': discover(json.load(sys.stdin.buffer))}
    except CatalogError as exc:
        result = {'error': str(exc)}
    except HTTPError as exc:
        msg = {401:'Clave rechazada.', 403:'Sin permiso para listar modelos.',
               404:'Este servicio no ofrece un catálogo en esa URL.', 429:'Límite de consultas. Inténtalo más tarde.'}
        result = {'error': msg.get(exc.code, 'No se pudo consultar el catálogo (HTTP %d).' % exc.code)}
    except (TimeoutError, URLError):
        result = {'error':'Sin conexión al catálogo. Revisa la URL y el servicio.'}
    except ImportError:
        result = {'error':'Falta el SDK del proveedor en el entorno de Python.'}
    except Exception:
        result = {'error':'No se pudo leer el catálogo. Comprueba la configuración del proveedor.'}
    print(json.dumps(result, ensure_ascii=True))


if __name__ == '__main__':
    main()
